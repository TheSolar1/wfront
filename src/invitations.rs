// ══════════════════════════════════════════════════════════════════
// invitations.rs — Inviter un ami par un lien
//
// - Chaque nation a un code : le lien /?ami=CODE.
// - L'ami choisit un pays libre pres du votre et recoit un petit bonus.
// - Vous recevez le votre quand l'ami joue pour de bon (un jour et cinq
//   batiments) : creer de faux comptes ne rapporte rien. Dix amis au plus.
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::monde::*;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const BONUS_CREDITS: f64 = 500.0;
pub const BONUS_MINERAIS: f64 = 200.0;
pub const BONUS_INFLUENCE: f64 = 20.0;
pub const PRIMES_MAX: usize = 10;
const ANCIENNETE: i64 = 86_400;
const BATIMENTS_MIN: f64 = 5.0;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Invitations {
    #[serde(default)]
    pub codes: BTreeMap<String, u32>,
    #[serde(default)]
    pub filleuls: Vec<Filleul>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Filleul {
    pub parrain: u32,
    pub filleul: u32,
    pub t: i64,
    /// Bonus du parrain deja verse.
    pub prime: bool,
}

/// Sans 0/O ni 1/I/L : un code peut se dicter.
const LETTRES: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

pub fn code_de(m: &Monde, pid: u32) -> Option<&str> {
    m.invitations.codes.iter().find(|x| *x.1 == pid).map(|x| x.0.as_str())
}

/// La nation derriere un code, si elle existe toujours.
pub fn parrain(m: &Monde, code: &str) -> Option<u32> {
    m.invitations.codes.get(&code.trim().to_uppercase()).copied().filter(|p| m.pays.get(p).map(|x| !x.elimine).unwrap_or(false))
}

fn offrir(m: &mut Monde, pid: u32) {
    if let Some(p) = m.pays.get_mut(&pid) {
        p.res[CR] += BONUS_CREDITS;
        p.res[ME] += BONUS_MINERAIS;
        p.influence = (p.influence + BONUS_INFLUENCE).min(1000.0);
    }
}

/// Une nation vient d'etre fondee avec un code d'invitation.
pub fn accueillir(m: &mut Monde, pid: u32, code: &str) {
    let Some(par) = parrain(m, code).filter(|&p| p != pid) else { return };
    offrir(m, pid);
    m.invitations.filleuls.push(Filleul { parrain: par, filleul: pid, t: chrono::Utc::now().timestamp(), prime: false });
    let (np, nf) = (m.nom_pays(par), m.nom_pays(pid));
    m.evenement(Some(pid), "victoire", format!("Invitation de {} : vous recevez {} crédits, {} minerais et {} d'influence.", np, BONUS_CREDITS, BONUS_MINERAIS, BONUS_INFLUENCE), None);
    let cap = m.pays.get(&pid).map(|p| p.capitale);
    m.evenement(Some(par), "annonce", format!("Votre ami a répondu à l'invitation : il dirige {}.", nf), cap);
}

pub fn evoluer(m: &mut Monde, dt: f64) {
    if (m.temps / 15.0).floor() == ((m.temps - dt) / 15.0).floor() {
        return;
    }
    // Un code pour chaque nation vivante.
    let sans: Vec<u32> = m.pays.values().filter(|p| !p.elimine && code_de(m, p.id).is_none()).map(|p| p.id).collect();
    let mut rng = rand::thread_rng();
    for pid in sans {
        let code: String = (0..7).map(|_| LETTRES[rng.gen_range(0..LETTRES.len())] as char).collect();
        m.invitations.codes.entry(code).or_insert(pid);
    }
    primes(m, chrono::Utc::now().timestamp());
}

fn primes(m: &mut Monde, maint: i64) {
    for k in 0..m.invitations.filleuls.len() {
        let f = m.invitations.filleuls[k].clone();
        let versees = m.invitations.filleuls.iter().filter(|x| x.parrain == f.parrain && x.prime).count();
        let joue = m.pays.get(&f.filleul).map(|p| !p.elimine && p.nb_bat.values().map(|&x| x as f64).sum::<f64>() >= BATIMENTS_MIN).unwrap_or(false);
        if f.prime || versees >= PRIMES_MAX || !joue || maint - f.t < ANCIENNETE || m.pays.get(&f.parrain).map(|p| p.elimine).unwrap_or(true) {
            continue;
        }
        m.invitations.filleuls[k].prime = true;
        offrir(m, f.parrain);
        let nf = m.nom_pays(f.filleul);
        m.evenement(Some(f.parrain), "victoire", format!("{}, que vous avez invité, s'installe pour de bon : vous recevez {} crédits, {} minerais et {} d'influence.", nf, BONUS_CREDITS, BONUS_MINERAIS, BONUS_INFLUENCE), None);
    }
}

pub fn vue(m: &Monde, pid: u32) -> Value {
    let l: Vec<Value> = m.invitations.filleuls.iter().filter(|f| f.parrain == pid).map(|f| json!({ "pays": f.filleul, "nom": m.nom_pays(f.filleul), "prime": f.prime })).collect();
    json!({ "code": code_de(m, pid), "amis": l, "max": PRIMES_MAX, "bonus": [BONUS_CREDITS, BONUS_MINERAIS, BONUS_INFLUENCE] })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, joueur, BASE_ID};
    use crate::jeu::{self, Regles};

    #[test]
    fn bonus_pour_les_deux_mais_pas_pour_un_faux_compte() {
        let r = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 1, &r);
        let a = jeu::pays_du_joueur(&m, BASE_ID).unwrap();
        for _ in 0..16 {
            jeu::tick(&mut m, 1.0);
        }
        let code = code_de(&m, a).unwrap().to_string();
        let ami = |m: &mut Monde, k: i64, nom: &str, code: &str| {
            jeu::commande(m, &joueur(BASE_ID - k), &json!({"action": "rejoindre", "nom": nom, "couleur": COULEURS_PAYS[k as usize], "spe": "industrielle", "ami": code}), &r).unwrap();
            jeu::pays_du_joueur(m, BASE_ID - k).unwrap()
        };
        let sans = ami(&mut m, 1, "Sansami", "ZZZZZZZ");
        let b = ami(&mut m, 2, "Filleul", &code.to_lowercase());
        assert_eq!(m.pays[&b].res[CR] - m.pays[&sans].res[CR], BONUS_CREDITS);
        assert_eq!(m.invitations.filleuls.len(), 1);
        let maint = chrono::Utc::now().timestamp();
        let avant = m.pays[&a].res[CR];
        primes(&mut m, maint);
        m.pays.get_mut(&b).unwrap().nb_bat.clear();
        primes(&mut m, maint + 2 * ANCIENNETE);
        assert_eq!(m.pays[&a].res[CR], avant, "rien tant que l'ami ne joue pas");
        m.pays.get_mut(&b).unwrap().nb_bat.insert("ville".into(), 5);
        primes(&mut m, maint + 2 * ANCIENNETE);
        primes(&mut m, maint + 3 * ANCIENNETE);
        assert_eq!(m.pays[&a].res[CR], avant + BONUS_CREDITS, "une seule fois");
    }
}
