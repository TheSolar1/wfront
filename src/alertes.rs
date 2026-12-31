// ══════════════════════════════════════════════════════════════════
// alertes.rs — Prevenir un joueur attaque, jeu ferme (Web Push)
//
// Le navigateur s'abonne (Parametres du jeu) et nous donne l'adresse de
// son service de notifications. Quand on attaque un joueur deconnecte, le
// message est chiffre pour son appareil (RFC 8291, aes128gcm) et signe
// avec notre cle (VAPID, RFC 8292). Cle et abonnements : data/push.json.
// ══════════════════════════════════════════════════════════════════

use aes_gcm::{aead::Aead, Aes128Gcm, KeyInit};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use hkdf::Hkdf;
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Sha256;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// Appareils par joueur.
const APPAREILS_MAX: usize = 5;
/// Une alerte par joueur toutes les 10 minutes au plus.
const PAUSE: i64 = 600;

/// Services de notifications des navigateurs. Le serveur envoie une requete
/// a l'adresse donnee par le joueur : seulement a ceux-la, jamais ailleurs.
const SERVICES: &[&str] = &["fcm.googleapis.com", "push.services.mozilla.com", "push.apple.com", "notify.windows.com"];

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Abonnement {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    #[serde(default)]
    pub langue: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Etat {
    /// Cle privee VAPID (32 octets en base64url).
    cle: String,
    #[serde(default)]
    abonnes: BTreeMap<i64, Vec<Abonnement>>,
}

pub struct Alertes {
    fichier: PathBuf,
    etat: Mutex<Etat>,
    derniers: Mutex<HashMap<i64, i64>>,
    essais: Mutex<HashMap<i64, i64>>,
    /// Qui envoie (adresse du site), demande par les services.
    site: String,
}

/// Hote d'une adresse https sans port ni identifiants, ou None.
fn hote(url: &str) -> Option<&str> {
    let h = url.strip_prefix("https://")?.split(['/', '?', '#']).next()?;
    let ok = !h.is_empty() && h.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-');
    ok.then_some(h)
}

fn service_connu(url: &str) -> bool {
    url.len() < 1000 && url.is_ascii() && hote(url).map(|h| SERVICES.iter().any(|s| h == *s || h.strip_suffix(s).map(|r| r.ends_with('.')).unwrap_or(false))).unwrap_or(false)
}

/// Base64url, avec ou sans « = ».
fn octets(s: &str) -> Option<Vec<u8>> {
    B64.decode(s.trim_end_matches('=')).ok()
}

impl Alertes {
    pub fn charger(fichier: PathBuf, site: &str) -> Alertes {
        let mut etat: Etat = std::fs::read_to_string(&fichier).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let nouvelle = octets(&etat.cle).and_then(|k| SigningKey::from_slice(&k).ok()).is_none();
        if nouvelle {
            // Une autre cle rend les anciens abonnements inutilisables.
            etat = Etat { cle: B64.encode(SigningKey::random(&mut rand::rngs::OsRng).to_bytes()), abonnes: BTreeMap::new() };
        }
        let site = if site.starts_with("https://") { site.trim_end_matches('/').to_string() } else { "https://github.com/TheSolar1/wfront".into() };
        let a = Alertes { fichier, etat: Mutex::new(etat), derniers: Mutex::new(HashMap::new()), essais: Mutex::new(HashMap::new()), site };
        if nouvelle {
            a.sauver(&a.etat.lock().unwrap());
        }
        a
    }

    fn sauver(&self, e: &Etat) {
        if let Some(d) = self.fichier.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = self.fichier.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_string(e).unwrap_or_default()).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, &self.fichier);
        }
    }

    fn cle(&self) -> SigningKey {
        SigningKey::from_slice(&octets(&self.etat.lock().unwrap().cle).unwrap_or_default()).expect("cle VAPID")
    }

    /// Cle publique, a donner au navigateur pour s'abonner.
    pub fn cle_publique(&self) -> String {
        B64.encode(self.cle().verifying_key().to_encoded_point(false).as_bytes())
    }

    pub fn abonner(&self, joueur: i64, a: Abonnement) -> Result<(), &'static str> {
        if !service_connu(&a.endpoint) {
            return Err("Service de notifications inconnu.");
        }
        let cle_ok = octets(&a.p256dh).and_then(|k| p256::PublicKey::from_sec1_bytes(&k).ok()).is_some();
        if !cle_ok || octets(&a.auth).map(|x| x.len()) != Some(16) {
            return Err("Abonnement invalide.");
        }
        let mut e = self.etat.lock().unwrap();
        // Un appareil n'appartient qu'au dernier joueur connecte dessus.
        for l in e.abonnes.values_mut() {
            l.retain(|x| x.endpoint != a.endpoint);
        }
        let l = e.abonnes.entry(joueur).or_default();
        l.push(a);
        let trop = l.len().saturating_sub(APPAREILS_MAX);
        l.drain(..trop);
        e.abonnes.retain(|_, l| !l.is_empty());
        self.sauver(&e);
        Ok(())
    }

    pub fn desabonner(&self, endpoint: &str) {
        let mut e = self.etat.lock().unwrap();
        for l in e.abonnes.values_mut() {
            l.retain(|x| x.endpoint != endpoint);
        }
        e.abonnes.retain(|_, l| !l.is_empty());
        self.sauver(&e);
    }

    pub fn appareils(&self, joueur: i64) -> Vec<Abonnement> {
        self.etat.lock().unwrap().abonnes.get(&joueur).cloned().unwrap_or_default()
    }

    /// Faut-il prevenir ce joueur maintenant ? (abonne, et pas deja prevenu
    /// il y a moins de dix minutes)
    pub fn a_prevenir(&self, joueur: i64, maint: i64) -> bool {
        if !self.etat.lock().unwrap().abonnes.contains_key(&joueur) {
            return false;
        }
        let mut d = self.derniers.lock().unwrap();
        d.retain(|_, t| maint - *t < PAUSE);
        if d.contains_key(&joueur) {
            return false;
        }
        d.insert(joueur, maint);
        true
    }

    /// Une notification d'essai toutes les 20 s au plus.
    pub fn essai_permis(&self, joueur: i64, maint: i64) -> bool {
        let mut d = self.essais.lock().unwrap();
        d.retain(|_, t| maint - *t < 20);
        d.insert(joueur, maint).is_none()
    }

    /// Jeton VAPID : prouve au service que l'envoi vient bien de nous.
    fn vapid(&self, endpoint: &str, maint: i64) -> Option<String> {
        let entete = B64.encode(r#"{"typ":"JWT","alg":"ES256"}"#);
        let corps = B64.encode(json!({ "aud": format!("https://{}", hote(endpoint)?), "exp": maint + 12 * 3600, "sub": self.site }).to_string());
        let sig: Signature = self.cle().sign(format!("{}.{}", entete, corps).as_bytes());
        Some(format!("vapid t={}.{}.{}, k={}", entete, corps, B64.encode(sig.to_bytes()), self.cle_publique()))
    }

    /// Envoie a un appareil (appel bloquant). Un abonnement mort est retire.
    pub fn envoyer(&self, a: &Abonnement, message: &Value) -> Result<(), String> {
        if !service_connu(&a.endpoint) {
            return Err("service inconnu".into());
        }
        let corps = chiffrer(a, message.to_string().as_bytes()).ok_or("chiffrement impossible")?;
        let jeton = self.vapid(&a.endpoint, chrono::Utc::now().timestamp()).ok_or("adresse invalide")?;
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).redirects(0).build();
        let r = agent
            .post(&a.endpoint)
            .set("Authorization", &jeton)
            .set("Content-Encoding", "aes128gcm")
            .set("Content-Type", "application/octet-stream")
            .set("TTL", "3600")
            .set("Urgency", "high")
            .send_bytes(&corps);
        match r {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(c, _)) => {
                if c == 404 || c == 410 {
                    self.desabonner(&a.endpoint);
                }
                Err(format!("refus {}", c))
            }
            Err(e) => Err(e.to_string()),
        }
    }
}

fn deriver<const N: usize>(sel: &[u8], secret: &[u8], info: &[u8]) -> [u8; N] {
    let mut r = [0u8; N];
    Hkdf::<Sha256>::new(Some(sel), secret).expand(info, &mut r).expect("longueur HKDF");
    r
}

fn chiffrer(a: &Abonnement, texte: &[u8]) -> Option<Vec<u8>> {
    let mut sel = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut sel);
    chiffrer_avec(a, texte, &p256::SecretKey::random(&mut rand::rngs::OsRng), &sel)
}

/// RFC 8291 : secret partage entre une cle jetable et celle de l'appareil.
fn chiffrer_avec(a: &Abonnement, texte: &[u8], jetable: &p256::SecretKey, sel: &[u8; 16]) -> Option<Vec<u8>> {
    let ua = p256::PublicKey::from_sec1_bytes(&octets(&a.p256dh)?).ok()?;
    let ua_pub = ua.to_encoded_point(false);
    let nous = jetable.public_key().to_encoded_point(false);
    let secret = p256::ecdh::diffie_hellman(jetable.to_nonzero_scalar(), ua.as_affine());
    let info = [b"WebPush: info\0".as_slice(), ua_pub.as_bytes(), nous.as_bytes()].concat();
    let ikm: [u8; 32] = deriver(&octets(&a.auth)?, secret.raw_secret_bytes(), &info);
    let cle: [u8; 16] = deriver(sel, &ikm, b"Content-Encoding: aes128gcm\0");
    let nonce: [u8; 12] = deriver(sel, &ikm, b"Content-Encoding: nonce\0");
    let clair = [texte, &[2u8]].concat();
    let code = Aes128Gcm::new(&cle.into()).encrypt(&nonce.into(), clair.as_slice()).ok()?;
    let mut r = sel.to_vec();
    r.extend(4096u32.to_be_bytes());
    r.push(nous.as_bytes().len() as u8);
    r.extend(nous.as_bytes());
    r.extend(code);
    Some(r)
}

/// Traductions des textes du serveur (static/js-en/dico.js) : une phrase
/// entiere, ou un modele avec {0}, {1}...
pub fn traduire(dico: &str, texte: &str) -> Option<String> {
    let json = &dico[dico.find("export default ")? + 15..];
    let d: BTreeMap<String, String> = serde_json::from_str(json.trim().trim_end_matches(';')).ok()?;
    if let Some(t) = d.get(texte) {
        return Some(t.clone());
    }
    let mut mieux: Option<(usize, String)> = None;
    for (fr, en) in d.iter().filter(|x| x.0.contains("{0}")) {
        let Some(vals) = lire_modele(fr, texte) else { continue };
        let poids = fr.len();
        if mieux.as_ref().map(|m| poids > m.0).unwrap_or(true) {
            let mut t = en.clone();
            for (n, v) in vals {
                t = t.replace(&format!("{{{}}}", n), v);
            }
            mieux = Some((poids, t));
        }
    }
    mieux.map(|x| x.1)
}

/// Valeurs de {0}, {1}... si `texte` suit ce modele.
fn lire_modele<'a>(modele: &str, texte: &'a str) -> Option<Vec<(String, &'a str)>> {
    let mut morceaux = modele.split('{');
    let mut reste = texte.strip_prefix(morceaux.next()?)?;
    let mut vals = Vec::new();
    for m in morceaux {
        let (n, suite) = m.split_once('}')?;
        let fin = if suite.is_empty() { reste.len() } else { reste.find(suite)? };
        vals.push((n.to_string(), &reste[..fin]));
        reste = &reste[fin + suite.len()..];
    }
    reste.is_empty().then_some(vals)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exemple complet de la RFC 8291 (annexe A).
    #[test]
    fn chiffrement_conforme_a_la_norme() {
        let a = Abonnement {
            endpoint: "https://fcm.googleapis.com/x".into(),
            p256dh: "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4".into(),
            auth: "BTBZMqHH6r4Tts7J_aSIgg".into(),
            langue: String::new(),
        };
        let cle = p256::SecretKey::from_slice(&octets("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw").unwrap()).unwrap();
        let sel: [u8; 16] = octets("DGv6ra1nlYgDCS1FRnbzlw").unwrap().try_into().unwrap();
        let r = chiffrer_avec(&a, b"When I grow up, I want to be a watermelon", &cle, &sel).unwrap();
        assert_eq!(B64.encode(r), "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN");
    }

    #[test]
    fn seulement_les_vrais_services() {
        for u in ["https://fcm.googleapis.com/fcm/send/abc", "https://updates.push.services.mozilla.com/wpush/v2/x", "https://web.push.apple.com/Q", "https://wns2-par02p.notify.windows.com/w/?token=x"] {
            assert!(service_connu(u), "{}", u);
        }
        for u in ["http://fcm.googleapis.com/x", "https://127.0.0.1/x", "https://evil.com/fcm.googleapis.com", "https://fcm.googleapis.com@evil.com/", "https://fcm.googleapis.com:8080/", "https://evilfcm.googleapis.com/x", "https://xpush.apple.com/"] {
            assert!(!service_connu(u), "{}", u);
        }
    }

    #[test]
    fn abonnement_garde_et_alertes_espacees() {
        let f = std::env::temp_dir().join(format!("wf-push-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&f);
        let a = Alertes::charger(f.clone(), "https://exemple.org/wfront/");
        let abo = |n: usize| Abonnement {
            endpoint: format!("https://fcm.googleapis.com/fcm/send/{}", n),
            p256dh: "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4".into(),
            auth: "BTBZMqHH6r4Tts7J_aSIgg".into(),
            langue: "fr".into(),
        };
        assert!(!a.a_prevenir(7, 1000), "pas abonne");
        for n in 0..8 {
            a.abonner(7, abo(n)).unwrap();
        }
        assert_eq!(a.appareils(7).len(), APPAREILS_MAX);
        a.abonner(8, abo(7)).unwrap();
        assert_eq!(a.appareils(7).len(), APPAREILS_MAX - 1, "l'appareil change de joueur");
        assert!(a.abonner(7, Abonnement { auth: "x".into(), ..abo(1) }).is_err());
        assert!(a.a_prevenir(7, 1000) && !a.a_prevenir(7, 1500) && a.a_prevenir(7, 1700));
        // Meme cle et memes abonnes apres un redemarrage.
        let b = Alertes::charger(f.clone(), "");
        assert_eq!((b.cle_publique(), b.appareils(8).len()), (a.cle_publique(), 1));
        // Jeton signe, verifiable avec la cle publique.
        let v = a.vapid("https://fcm.googleapis.com/x", 0).unwrap();
        let t = v.strip_prefix("vapid t=").unwrap().split(',').next().unwrap();
        let (msg, sig) = t.rsplit_once('.').unwrap();
        use p256::ecdsa::signature::Verifier;
        a.cle().verifying_key().verify(msg.as_bytes(), &Signature::from_slice(&octets(sig).unwrap()).unwrap()).unwrap();
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn traduction_des_alertes() {
        let d = include_str!("../static/js-en/dico.js");
        let t = traduire(d, "Allemagne vous déclare la guerre !").unwrap();
        assert!(t.contains("Allemagne") && !t.contains("guerre") && !t.contains('{'), "{}", t);
        let t = traduire(d, "Missile entrant tiré par Allemagne ! Impact dans 42 s.").unwrap();
        assert!(t.contains("42") && !t.contains("entrant"), "{}", t);
        assert!(traduire(d, "Phrase inconnue du jeu").is_none());
    }
}
