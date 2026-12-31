// ══════════════════════════════════════════════════════════════════
// generaux.rs — Generaux
//
// Un general commande un front. Chacun a un style (attaque, defense,
// rapidite) et prend de l'experience au combat. Sans ordre, les generaux
// libres rejoignent seuls les fronts, meme hors ligne. Un general battu
// peut etre blesse, ou mourir.
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::monde::*;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Clone)]
pub struct General {
    pub id: u32,
    pub nom: String,
    /// attaque, defense ou rapidite.
    pub style: String,
    #[serde(default)]
    pub xp: f64,
    /// Offensive (Attaque.id) qu'il commande.
    #[serde(default)]
    pub front: Option<u32>,
    /// Choisi a la main : ne change plus de front tout seul.
    #[serde(default)]
    pub fixe: bool,
    /// Blesse jusqu'a (temps de jeu).
    #[serde(default)]
    pub blesse: f64,
    #[serde(default)]
    pub victoires: u32,
}

pub const STYLES: &[(&str, &str, &str, &str)] = &[
    ("attaque", "Offensif", "hand-fist", "+10 % de force quand vous attaquez, +4 % par niveau."),
    ("defense", "Défensif", "shield-halved", "+10 % de force quand vous défendez, +4 % par niveau."),
    ("rapidite", "Rapide", "gauge-high", "Le front bouge 25 % plus vite en votre faveur, +10 % par niveau."),
];
/// Experience requise pour chaque grade.
pub const NIVEAUX: [f64; 5] = [0.0, 50.0, 150.0, 350.0, 700.0];
pub const GRADES: [&str; 5] = ["Général de brigade", "Général de division", "Général de corps d'armée", "Général d'armée", "Maréchal"];
const NOMS: &[&str] = &[
    "Marchand", "Keller", "Moreau", "Novak", "Silva", "Tanaka", "Haddad", "Okafor", "Lindqvist", "Sorokin", "Castillo", "Byrne", "Ferrante", "Kovacs", "Yildiz",
    "Pham", "Mehta", "Larsen", "Duval", "Brandt", "Costa", "Volkov", "Baek", "Zhao", "Diallo", "Benali", "Torres", "Jansen", "Popescu", "Laurent",
];
pub const INFLUENCE: f64 = 30.0;
pub const MAX: usize = 5;
const CONVALESCENCE: f64 = 6.0 * 3600.0;

pub fn niveau(xp: f64) -> usize {
    NIVEAUX.iter().filter(|&&x| xp >= x).count()
}

/// Places : une, plus une tous les 3 niveaux de caserne.
pub fn places(p: &Pays) -> usize {
    (1 + p.nb_bat.get("caserne").copied().unwrap_or(0) as usize / 3).min(MAX)
}

pub fn prix(p: &Pays) -> f64 {
    5000.0 * (1 + p.generaux.len()) as f64
}

/// (force, vitesse du front) apportees au camp `pid` sur le front `a`.
pub fn apport(m: &Monde, pid: u32, a: u32, attaquant: bool) -> (f64, f64) {
    let Some(g) = m.pays.get(&pid).and_then(|p| p.generaux.iter().find(|g| g.front == Some(a))) else { return (1.0, 1.0) };
    let n = niveau(g.xp) as f64 - 1.0;
    match (g.style.as_str(), attaquant) {
        ("attaque", true) | ("defense", false) => (1.10 + 0.04 * n, 1.0),
        ("rapidite", _) => (1.04, 1.25 + 0.10 * n),
        _ => (1.04, 1.0),
    }
}

/// Experience gagnee au feu.
pub fn combat(m: &mut Monde, pid: u32, a: u32, morts_ennemis: f64, dt: f64) {
    let Some(g) = m.pays.get_mut(&pid).and_then(|p| p.generaux.iter_mut().find(|g| g.front == Some(a))) else { return };
    let avant = niveau(g.xp);
    g.xp += dt * 0.02 + morts_ennemis / 40.0;
    let apres = niveau(g.xp);
    if apres > avant {
        let t = format!("{} est promu : {}.", g.nom, GRADES[apres - 1]);
        m.evenement(Some(pid), "victoire", t, None);
    }
}

/// La bataille est finie : gloire, blessure ou mort.
pub fn fin(m: &mut Monde, a: &Attaque) {
    let Some(d) = a.cible else { return };
    let combattu = a.pertes_att + a.pertes_def > 0.0;
    let battu_att = a.troupes < 1.0;
    let battu_def = !battu_att && a.prises > 0 && a.defense < 1.0;
    let mut rng = rand::thread_rng();
    for (pid, battu, gagne) in [(a.de, battu_att, battu_def), (d, battu_def, battu_att)] {
        let temps = m.temps;
        let Some(p) = m.pays.get_mut(&pid) else { continue };
        let Some(k) = p.generaux.iter().position(|g| g.front == Some(a.id)) else { continue };
        let g = &mut p.generaux[k];
        g.front = None;
        g.fixe = false;
        if !combattu {
            continue;
        }
        if gagne {
            g.xp += 15.0;
            g.victoires += 1;
        }
        let x: f64 = rng.gen();
        let nom = g.nom.clone();
        if x < if battu { 0.2 } else { 0.02 } {
            p.generaux.remove(k);
            p.deuil += 50.0;
            m.evenement(Some(pid), "alerte", format!("Le général {} est tombé au combat.", nom), a.front);
        } else if battu && x < 0.55 {
            g.blesse = temps + CONVALESCENCE;
            m.evenement(Some(pid), "alerte", format!("Le général {} est blessé : il revient dans 6 heures.", nom), a.front);
        }
    }
}

/// Toutes les 5 secondes : les generaux libres rejoignent les fronts.
pub fn evoluer(m: &mut Monde, dt: f64) {
    if (m.temps / 5.0).floor() == ((m.temps - dt) / 5.0).floor() {
        return;
    }
    // (front, attaquant, defenseur, soldats engages)
    let fronts: Vec<(u32, u32, u32, f64)> = m.attaques.values().filter(|a| a.bateau.is_none()).filter_map(|a| Some((a.id, a.de, a.cible?, a.troupes))).collect();
    let temps = m.temps;
    for p in m.pays.values_mut().filter(|p| !p.generaux.is_empty()) {
        let mut miens: Vec<_> = fronts.iter().filter(|f| f.1 == p.id || f.2 == p.id).collect();
        for g in p.generaux.iter_mut() {
            if g.front.map(|f| !miens.iter().any(|x| x.0 == f)).unwrap_or(false) {
                g.front = None;
                g.fixe = false;
            }
        }
        miens.sort_by(|a, b| b.3.total_cmp(&a.3));
        for f in miens {
            if p.generaux.iter().any(|g| g.front == Some(f.0)) {
                continue;
            }
            let voulu = if f.1 == p.id { "attaque" } else { "defense" };
            let libre = p
                .generaux
                .iter_mut()
                .filter(|g| g.front.is_none() && !g.fixe && g.blesse <= temps)
                .max_by(|a, b| {
                    let v = |g: &General| (if g.style == voulu { 100.0 } else if g.style == "rapidite" { 50.0 } else { 0.0 }) + niveau(g.xp) as f64;
                    v(a).total_cmp(&v(b))
                });
            if let Some(g) = libre {
                g.front = Some(f.0);
            }
        }
    }
}

pub fn commande(m: &mut Monde, pid: u32, cmd: &Value) -> Result<String, String> {
    let id = cmd.get("id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    let temps = m.temps;
    match cmd.get("action").and_then(|v| v.as_str()).unwrap_or("") {
        "general_nommer" => {
            let style = cmd.get("style").and_then(|v| v.as_str()).unwrap_or("");
            let def = STYLES.iter().find(|x| x.0 == style).ok_or("Style inconnu.")?;
            let gid = m.nouvel_id();
            let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
            if p.generaux.len() >= places(p) {
                return Err(if p.generaux.len() >= MAX { "Vous avez déjà cinq généraux.".into() } else { "Il faut plus de casernes : un général de plus tous les 3 niveaux.".into() });
            }
            let prix = prix(p);
            if p.res[CR] < prix || p.influence < INFLUENCE {
                return Err(format!("Nommer un général coûte {} crédits et {} d'influence.", prix, INFLUENCE));
            }
            let voulu = crate::jeu::texte_propre(cmd.get("nom").and_then(|v| v.as_str()).unwrap_or(""), 24);
            let libres: Vec<&str> = NOMS.iter().copied().filter(|n| !p.generaux.iter().any(|g| g.nom == *n)).collect();
            let nom = if voulu.chars().count() >= 2 { voulu } else { libres[rand::thread_rng().gen_range(0..libres.len())].to_string() };
            p.res[CR] -= prix;
            p.influence -= INFLUENCE;
            p.generaux.push(General { id: gid, nom: nom.clone(), style: style.into(), xp: 0.0, front: None, fixe: false, blesse: 0.0, victoires: 0 });
            Ok(format!("{} prend son commandement. Style : {}.", nom, def.1.to_lowercase()))
        }
        "general_renvoyer" => {
            let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
            let k = p.generaux.iter().position(|g| g.id == id).ok_or("Général introuvable.")?;
            let g = p.generaux.remove(k);
            Ok(format!("{} prend sa retraite.", g.nom))
        }
        // `front` absent : retour en reserve.
        "general_front" => {
            let front = cmd.get("front").and_then(|v| v.as_u64()).map(|x| x as u32);
            if let Some(f) = front {
                let a = m.attaques.get(&f).ok_or("Ce front n'existe plus.")?;
                if a.cible.is_none() || (a.de != pid && a.cible != Some(pid)) {
                    return Err("Ce front ne vous concerne pas.".into());
                }
            }
            let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
            let k = p.generaux.iter().position(|g| g.id == id).ok_or("Général introuvable.")?;
            if front.is_some() && p.generaux[k].blesse > temps {
                return Err("Ce général est blessé.".into());
            }
            for g in p.generaux.iter_mut().filter(|g| front.is_some() && g.front == front) {
                g.front = None;
                g.fixe = false;
            }
            let g = &mut p.generaux[k];
            g.front = front;
            g.fixe = front.is_some();
            Ok(if front.is_some() { format!("{} prend le commandement de ce front.", g.nom) } else { format!("{} revient à l'état-major.", g.nom) })
        }
        _ => Err("Ordre inconnu.".into()),
    }
}

pub fn defs() -> Value {
    json!({ "styles": STYLES, "niveaux": NIVEAUX, "grades": GRADES, "influence": INFLUENCE })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, joueur, BASE_ID};
    use crate::jeu::{self, Regles};

    const REGLES: Regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };

    #[test]
    fn nomination_affectation_et_experience() {
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 2, &REGLES);
        let (a, b) = (jeu::pays_du_joueur(&m, BASE_ID).unwrap(), jeu::pays_du_joueur(&m, BASE_ID - 1).unwrap());
        let nommer = json!({"action": "general_nommer", "style": "attaque", "nom": "Test"});
        m.pays.get_mut(&a).unwrap().influence = 0.0;
        assert!(jeu::commande(&mut m, &joueur(BASE_ID), &nommer, &REGLES).is_err());
        let p = m.pays.get_mut(&a).unwrap();
        p.influence = 200.0;
        p.res[CR] = 1e6;
        jeu::commande(&mut m, &joueur(BASE_ID), &nommer, &REGLES).unwrap();
        assert!(jeu::commande(&mut m, &joueur(BASE_ID), &nommer, &REGLES).is_err(), "une seule place sans caserne");
        let case = m.pays[&b].capitale;
        let mut att = Attaque::nouvelle(77, a, Some(b), 500.0, case, None);
        m.attaques.insert(77, att.clone());
        m.temps = 5.0;
        evoluer(&mut m, 1.0);
        assert_eq!(m.pays[&a].generaux[0].front, Some(77), "il rejoint le front tout seul");
        assert_eq!(apport(&m, a, 77, true).0, 1.10);
        combat(&mut m, a, 77, 2400.0, 1.0);
        assert_eq!(niveau(m.pays[&a].generaux[0].xp), 2);
        assert!((apport(&m, a, 77, true).0 - 1.14).abs() < 1e-9);
        // Defaites repetees : il finit blesse ou mort.
        att.troupes = 0.0;
        att.pertes_att = 500.0;
        let mut touche = false;
        for _ in 0..60 {
            if let Some(g) = m.pays.get_mut(&a).unwrap().generaux.first_mut() {
                g.front = Some(77);
            }
            fin(&mut m, &att);
            touche |= m.pays[&a].generaux.first().map(|g| g.blesse > 0.0).unwrap_or(true);
        }
        assert!(touche);
    }
}
