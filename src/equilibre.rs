// ══════════════════════════════════════════════════════════════════
// equilibre.rs — Un monde sans fin ou les nouveaux ont leur chance
//
// - Protection : personne n'attaque un nouveau venu, sauf s'il attaque.
// - Geants : declarer la guerre a bien plus petit que soi coute cher en
//   influence et en opinion.
// - Classement de la semaine : les progres depuis lundi, compares a la
//   taille du pays. Les trois premiers gagnent de l'influence.
// ══════════════════════════════════════════════════════════════════

use crate::jeu::{self, Bilan};
use crate::monde::*;
use crate::strategie::EffetDurable;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

/// Un pays est « bien plus petit » a partir de ce rapport de puissance.
pub const RAPPORT_GEANT: f64 = 3.0;
const INFLUENCE_GEANT: f64 = 40.0;
const OPINION_GEANT: f64 = 12.0;
const DUREE_GEANT: i64 = 48 * 3600;

const SEMAINE: i64 = 7 * 86_400;
pub const PRIMES: [f64; 3] = [60.0, 40.0, 20.0];
/// Nations necessaires pour qu'un podium compte.
const PODIUM_MIN: usize = 2;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Semaine {
    /// Lundi 0 h (UTC) de la semaine en cours.
    #[serde(default)]
    pub debut: i64,
    /// Score de chaque nation au debut (ou a son arrivee).
    #[serde(default)]
    pub bases: BTreeMap<u32, f64>,
    /// Podiums passes, du plus recent au plus ancien.
    #[serde(default)]
    pub podiums: Vec<Podium>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Podium {
    pub debut: i64,
    /// (nom du pays, joueur, progres)
    pub rangs: Vec<(String, String, f64)>,
}

fn lundi(t: i64) -> i64 {
    // Le 1er janvier 1970 etait un jeudi.
    (t - 4 * 86_400).div_euclid(SEMAINE) * SEMAINE + 4 * 86_400
}

fn score(p: &Pays, b: &Bilan) -> f64 {
    jeu::scores(p, b)["global"].as_f64().unwrap_or(0.0)
}

/// Progres de la semaine, en % de la taille du pays (un tres petit pays est
/// compte comme la moitie de la moyenne, sinon une case suffirait a gagner).
pub fn progres(m: &Monde, bl: &HashMap<u32, Bilan>) -> BTreeMap<u32, f64> {
    let bases = &m.semaine.bases;
    let moyenne = bases.values().sum::<f64>() / bases.len().max(1) as f64;
    m.pays
        .values()
        .filter(|p| !p.elimine)
        .filter_map(|p| {
            let base = *bases.get(&p.id)?;
            let s = score(p, bl.get(&p.id)?);
            Some((p.id, ((s - base) / base.max(moyenne / 2.0).max(1.0) * 1000.0).round() / 10.0))
        })
        .collect()
}

pub fn evoluer(m: &mut Monde, bl: &HashMap<u32, Bilan>, dt: f64) {
    if m.semaine.debut > 0 && (m.temps / 30.0).floor() == ((m.temps - dt) / 30.0).floor() {
        return;
    }
    avancer(m, bl, chrono::Utc::now().timestamp());
}

fn avancer(m: &mut Monde, bl: &HashMap<u32, Bilan>, maint: i64) {
    let l = lundi(maint);
    if m.semaine.debut != l {
        if m.semaine.debut > 0 {
            podium(m, bl);
        }
        m.semaine.debut = l;
        m.semaine.bases.clear();
    }
    let vivants: Vec<(u32, f64)> = m.pays.values().filter(|p| !p.elimine).filter_map(|p| Some((p.id, score(p, bl.get(&p.id)?)))).collect();
    m.semaine.bases.retain(|k, _| vivants.iter().any(|v| v.0 == *k));
    for (id, s) in vivants {
        m.semaine.bases.entry(id).or_insert(s);
    }
}

fn podium(m: &mut Monde, bl: &HashMap<u32, Bilan>) {
    let mut v: Vec<(u32, f64)> = progres(m, bl).into_iter().filter(|x| x.1 > 0.0).collect();
    if m.semaine.bases.len() < PODIUM_MIN || v.is_empty() {
        return;
    }
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(PRIMES.len());
    let rangs = v.iter().map(|&(id, x)| (m.nom_pays(id), m.pays[&id].joueur.clone(), x)).collect();
    m.semaine.podiums.insert(0, Podium { debut: m.semaine.debut, rangs });
    m.semaine.podiums.truncate(12);
    for (k, &(id, _)) in v.iter().enumerate() {
        if let Some(p) = m.pays.get_mut(&id) {
            p.influence = (p.influence + PRIMES[k]).min(1000.0);
        }
        m.evenement(Some(id), "victoire", format!("Classement de la semaine : vous finissez à la place {} et gagnez {} d'influence.", k + 1, PRIMES[k]), None);
    }
    let nom = m.nom_pays(v[0].0);
    m.evenement(None, "annonce", format!("Meilleure progression de la semaine : {}. Le classement repart à zéro.", nom), None);
}

pub fn vue(m: &Monde, bl: &HashMap<u32, Bilan>) -> Value {
    json!({ "fin": m.semaine.debut + SEMAINE, "progres": progres(m, bl), "podiums": m.semaine.podiums, "primes": PRIMES })
}

/// Viser une nation (offensive, parachutage, raid, missile) : interdit si
/// elle est protegee, et l'attaquant perd sa propre protection.
pub fn viser(m: &mut Monde, pid: u32, cible: Option<u32>, maint: i64) -> Result<(), String> {
    let Some(d) = cible.filter(|&d| d != pid) else { return Ok(()) };
    if m.pays.get(&d).map(|p| p.protection > maint).unwrap_or(false) {
        return Err("Cette nation est encore sous protection.".into());
    }
    if let Some(p) = m.pays.get_mut(&pid) {
        p.protection = 0;
    }
    Ok(())
}

/// Guerre declaree : le monde juge ceux qui s'en prennent a plus petit.
pub fn juger(m: &mut Monde, pid: u32, cible: u32) -> bool {
    let bl = jeu::bilans(m);
    let s = |id: u32| m.pays.get(&id).zip(bl.get(&id)).map(|(p, b)| score(p, b)).unwrap_or(0.0);
    if s(pid) < RAPPORT_GEANT * s(cible).max(1.0) {
        return false;
    }
    let fin = chrono::Utc::now().timestamp() + DUREE_GEANT;
    let p = m.pays.get_mut(&pid).unwrap();
    p.influence = (p.influence - INFLUENCE_GEANT).max(0.0);
    p.opinion = (p.opinion - OPINION_GEANT).max(0.0);
    p.strat.effets.push(EffetDurable { source: "Guerre contre un petit pays".into(), genre: "opinion".into(), v: -OPINION_GEANT, fin });
    let (na, nc) = (m.nom_pays(pid), m.nom_pays(cible));
    m.evenement(None, "diplomatie", format!("Le monde condamne {}, qui s'en prend à bien plus petit que lui : {}.", na, nc), None);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, joueur, BASE_ID};
    use crate::jeu::Regles;

    fn regles(j: i64) -> Regles {
        Regles { protection_s: j * 86_400, vitesse: 1.0, monde_reel: false, largeur_monde: 500 }
    }

    fn monde(j: i64) -> (Monde, u32, u32) {
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 2, &regles(j));
        for p in m.pays.values_mut() {
            p.influence = 500.0;
        }
        let (a, b) = (jeu::pays_du_joueur(&m, BASE_ID).unwrap(), jeu::pays_du_joueur(&m, BASE_ID - 1).unwrap());
        (m, a, b)
    }

    fn guerre(m: &mut Monde, qui: i64, contre: u32) -> Result<String, String> {
        jeu::commande(m, &joueur(BASE_ID - qui), &json!({"action": "guerre", "pays": contre}), &regles(7))
    }

    #[test]
    fn protection_de_sept_jours_sauf_si_on_attaque() {
        let (mut m, a, b) = monde(7);
        m.pays.get_mut(&a).unwrap().protection = 0;
        assert!(guerre(&mut m, 0, b).is_err());
        guerre(&mut m, 1, a).unwrap();
        assert_eq!(m.pays[&b].protection, 0, "qui attaque n'est plus protege");
        assert!(viser(&mut m, a, Some(b), 0).is_ok());
    }

    #[test]
    fn les_geants_sont_juges() {
        let (mut m, a, b) = monde(0);
        guerre(&mut m, 0, b).unwrap();
        assert_eq!(m.pays[&a].influence, 490.0, "taille comparable : pas de malus");
        let (mut m, a, b) = monde(0);
        for i in 0..m.cases.len() {
            if m.cases[i].proprio.is_none() {
                m.cases[i].proprio = Some(a);
            }
        }
        guerre(&mut m, 0, b).unwrap();
        assert_eq!(m.pays[&a].influence, 450.0);
        assert!(crate::strategie::mods(&m, &m.pays[&a]).opinion.iter().any(|x| x.1 < 0.0));
    }

    #[test]
    fn classement_de_la_semaine() {
        assert_eq!(lundi(1_798_711_200), 1_798_416_000, "jeudi 31 decembre 2026 -> lundi 28");
        let (mut m, a, b) = monde(0);
        let t = 1_798_711_200;
        let bl = jeu::bilans(&m);
        avancer(&mut m, &bl, t);
        assert!(progres(&m, &bl).values().all(|&x| x == 0.0));
        let libres: Vec<usize> = (0..m.cases.len()).filter(|&i| m.cases[i].proprio.is_none()).take(40).collect();
        for i in libres {
            m.cases[i].proprio = Some(b);
        }
        let bl = jeu::bilans(&m);
        assert!(progres(&m, &bl)[&b] > progres(&m, &bl)[&a]);
        avancer(&mut m, &bl, t + SEMAINE);
        assert_eq!(m.semaine.podiums.len(), 1);
        assert_eq!(m.pays[&b].influence, 560.0);
        assert!(progres(&m, &bl).values().all(|&x| x == 0.0), "tout repart a zero");
    }
}
