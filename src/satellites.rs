// ══════════════════════════════════════════════════════════════════
// satellites.rs — Satellites
//
// Lances depuis un centre spatial, ils restent quelques jours en orbite.
// - observation : on voit tout le territoire d'un pays, et son armee ;
// - guidage : missiles de 25 % plus longue portee, bien plus durs a abattre ;
// - alerte : les tirs ennemis sont vus des le depart (sinon a mi-course,
//   au quart avec une station radar), et la defense tire une fois de plus.
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::monde::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

#[derive(Serialize, Deserialize, Clone)]
pub struct Satellite {
    pub id: u32,
    pub genre: String,
    /// Pays observe.
    #[serde(default)]
    pub cible: Option<u32>,
    /// En orbite a partir de (temps de jeu).
    pub pret: f64,
    /// Fin de vie (unix).
    pub fin: i64,
}

#[derive(Serialize)]
pub struct SatDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub desc: &'static str,
    pub credits: f64,
    pub minerais: f64,
    pub rares: f64,
    pub jours: i64,
}

pub const SATELLITES: &[SatDef] = &[
    SatDef { id: "observation", nom: "Satellite d'observation", icone: "binoculars", desc: "Montre tout le territoire d'un pays de votre choix, ses soldats et son matériel. On peut changer de pays à tout moment.", credits: 40_000.0, minerais: 1500.0, rares: 60.0, jours: 7 },
    SatDef { id: "guidage", nom: "Satellite de guidage", icone: "location-crosshairs", desc: "Vos missiles vont 25 % plus loin et sont 30 % plus difficiles à intercepter.", credits: 60_000.0, minerais: 2000.0, rares: 90.0, jours: 7 },
    SatDef { id: "alerte", nom: "Satellite d'alerte", icone: "satellite", desc: "Voit partir les missiles ennemis dès le tir. Vos intercepteurs ont un essai de plus.", credits: 50_000.0, minerais: 1800.0, rares: 70.0, jours: 10 },
];

const MISE_EN_ORBITE: f64 = 300.0;
const MAX: usize = 6;

pub fn a(m: &Monde, pid: u32, genre: &str) -> bool {
    m.pays.get(&pid).map(|p| p.satellites.iter().any(|s| s.genre == genre && s.pret <= m.temps)).unwrap_or(false)
}

/// Pays observes depuis l'espace.
pub fn observes(m: &Monde, pid: u32) -> Vec<u32> {
    m.pays.get(&pid).map(|p| p.satellites.iter().filter(|s| s.genre == "observation" && s.pret <= m.temps).filter_map(|s| s.cible).collect()).unwrap_or_default()
}

/// Part du vol a partir de laquelle `pid` voit arriver un missile.
pub fn detection(m: &Monde, pid: u32) -> f64 {
    if a(m, pid, "alerte") {
        0.0
    } else if m.pays.get(&pid).and_then(|p| p.nb_bat.get("radar")).copied().unwrap_or(0) > 0 {
        0.25
    } else {
        0.5
    }
}

pub fn places(p: &Pays) -> usize {
    (p.nb_bat.get("centre_spatial").copied().unwrap_or(0) as usize * 2).min(MAX)
}

pub fn commande(m: &mut Monde, pid: u32, cmd: &Value) -> Result<String, String> {
    let cible = cmd.get("pays").and_then(|v| v.as_u64()).map(|x| x as u32);
    let valide = |m: &Monde, c: Option<u32>| c.filter(|&c| c != pid && m.pays.get(&c).map(|p| !p.elimine).unwrap_or(false)).ok_or_else(|| "Choisissez le pays à observer.".to_string());
    match cmd.get("action").and_then(|v| v.as_str()).unwrap_or("") {
        "satellite_lancer" => {
            let genre = cmd.get("genre").and_then(|v| v.as_str()).unwrap_or("");
            let d = SATELLITES.iter().find(|d| d.id == genre).ok_or("Satellite inconnu.")?;
            let cible = if d.id == "observation" { Some(valide(m, cible)?) } else { None };
            let p = &m.pays[&pid];
            let (base, _) = crate::armee::base_proche(m, pid, "centre_spatial", p.capitale).ok_or("Il faut un centre spatial.")?;
            if p.satellites.len() >= places(p) {
                return Err("Trop de satellites : améliorez votre centre spatial (deux par niveau, six au plus).".into());
            }
            if d.id != "observation" && p.satellites.iter().any(|s| s.genre == d.id) {
                return Err("Vous en avez déjà un en orbite.".into());
            }
            if p.res[CR] < d.credits || p.res[ME] < d.minerais || p.res[TR] < d.rares {
                return Err(format!("Il faut {} crédits, {} minerais et {} minéraux rares.", d.credits, d.minerais, d.rares));
            }
            let id = m.nouvel_id();
            let (pret, fin) = (m.temps + MISE_EN_ORBITE, chrono::Utc::now().timestamp() + d.jours * 86_400);
            let p = m.pays.get_mut(&pid).unwrap();
            p.res[CR] -= d.credits;
            p.res[ME] -= d.minerais;
            p.res[TR] -= d.rares;
            p.satellites.push(Satellite { id, genre: d.id.into(), cible, pret, fin });
            m.effets.push(Effet { genre: "fusee".into(), case: base, rayon: 0 });
            let nom = m.nom_pays(pid);
            m.evenement(None, "annonce", format!("{} lance un satellite.", nom), Some(base));
            Ok(format!("Décollage ! {} en service dans 5 minutes, pour {} jours.", d.nom, d.jours))
        }
        "satellite_viser" => {
            let c = valide(m, cible)?;
            let id = cmd.get("id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let nom = m.nom_pays(c);
            let s = m.pays.get_mut(&pid).and_then(|p| p.satellites.iter_mut().find(|s| s.id == id && s.genre == "observation")).ok_or("Satellite introuvable.")?;
            s.cible = Some(c);
            Ok(format!("Le satellite observe maintenant {}.", nom))
        }
        _ => Err("Ordre inconnu.".into()),
    }
}

pub fn evoluer(m: &mut Monde) {
    let maint = chrono::Utc::now().timestamp();
    let mut finis = Vec::new();
    for p in m.pays.values_mut().filter(|p| !p.satellites.is_empty()) {
        p.satellites.retain(|s| {
            if s.fin <= maint {
                finis.push((p.id, s.genre.clone()));
            }
            s.fin > maint
        });
    }
    for (pid, g) in finis {
        let nom = SATELLITES.iter().find(|d| d.id == g).map(|d| d.nom).unwrap_or("Satellite");
        m.evenement(Some(pid), "info", format!("{} : fin de vie, il brûle dans l'atmosphère.", nom), None);
    }
}

/// Armee des pays observes.
pub fn renseignements(m: &Monde, pid: u32) -> Value {
    let mut o = Map::new();
    for c in observes(m, pid) {
        if let Some(p) = m.pays.get(&c) {
            o.insert(c.to_string(), json!({ "troupes": p.troupes.floor(), "materiel": p.materiel }));
        }
    }
    Value::Object(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, joueur, BASE_ID};
    use crate::jeu::{self, Regles};

    #[test]
    fn lancement_vision_et_detection() {
        let regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 2, &regles);
        let (a_, b_) = (jeu::pays_du_joueur(&m, BASE_ID).unwrap(), jeu::pays_du_joueur(&m, BASE_ID - 1).unwrap());
        let lancer = |m: &mut Monde, g: &str| jeu::commande(m, &joueur(BASE_ID), &json!({"action": "satellite_lancer", "genre": g, "pays": b_}), &regles);
        m.pays.get_mut(&a_).unwrap().res = [1e6; NB_RES];
        assert!(lancer(&mut m, "observation").is_err(), "sans centre spatial");
        let i = m.voisins(m.pays[&a_].capitale).into_iter().find(|&v| m.cases[v].proprio == Some(a_)).unwrap();
        m.cases[i].bat = Some("centre_spatial".into());
        m.cases[i].niv = 1;
        m.pays.get_mut(&a_).unwrap().nb_bat.insert("centre_spatial".into(), 1);
        lancer(&mut m, "observation").unwrap();
        lancer(&mut m, "alerte").unwrap();
        assert!(lancer(&mut m, "guidage").is_err(), "deux par niveau");
        assert_eq!(detection(&m, a_), 0.5);
        m.temps += MISE_EN_ORBITE + 1.0;
        assert_eq!(detection(&m, a_), 0.0);
        let cap = m.pays[&b_].capitale;
        let v = crate::vue::visions(&m, &jeu::bilans(&m), &[a_].into());
        assert!(v.vue[&a_][cap], "le pays observe est visible");
        assert!(renseignements(&m, a_).get(b_.to_string()).is_some());
        for s in m.pays.get_mut(&a_).unwrap().satellites.iter_mut() {
            s.fin = 0;
        }
        evoluer(&mut m);
        assert!(m.pays[&a_].satellites.is_empty());
    }
}
