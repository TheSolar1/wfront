// ══════════════════════════════════════════════════════════════════
// marine.rs — Blocus maritime
//
// En guerre, une flotte peut fermer les ports ennemis : plus d'accords
// commerciaux, 25 % de frais au marche, aucun debarquement, et l'opinion
// baisse. A son arrivee, elle combat la flotte restee au port. Le pays
// bloque (ou un allie en guerre) la chasse avec ses navires et ses
// batteries cotieres, ou la coule au missile antinavire. Les navires du
// blocus ne sont plus au port tant qu'il dure.
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::monde::*;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub type Flotte = BTreeMap<String, u32>;

#[derive(Serialize, Deserialize, Clone)]
pub struct Blocus {
    pub id: u32,
    pub de: u32,
    pub contre: u32,
    pub flotte: Flotte,
    /// Case de mer ou la flotte se tient.
    pub case: usize,
    /// Temps de jeu de l'arrivee.
    pub arrivee: f64,
    #[serde(default)]
    pub actif: bool,
    pub depuis: i64,
}

pub const FRAIS: f64 = 0.25;
pub const OPINION: f64 = -8.0;
/// Puissance d'un niveau de batterie cotiere contre une flotte.
const BATTERIE: f64 = 6.0;

fn est_navire(t: &str) -> bool {
    unite(t).map(|u| u.domaine == DOM_MER).unwrap_or(false)
}

pub fn flotte_au_port(p: &Pays) -> Flotte {
    p.materiel.iter().filter(|(t, &n)| n > 0 && est_navire(t)).map(|(t, &n)| (t.clone(), n)).collect()
}

pub fn puissance(f: &Flotte) -> f64 {
    f.iter().filter_map(|(t, &n)| unite(t).map(|u| u.puissance * n as f64)).sum()
}

fn navires(f: &Flotte) -> u32 {
    f.values().sum()
}

pub fn bloque(m: &Monde, pid: u32) -> Option<&Blocus> {
    m.blocus.iter().find(|b| b.contre == pid && b.actif)
}

/// Pertes d'une flotte (part 0 a 1), au hasard pour les fractions.
fn couler(f: &mut Flotte, part: f64, rng: &mut impl Rng) -> u32 {
    let mut perdus = 0;
    for n in f.values_mut() {
        let x = *n as f64 * part.clamp(0.0, 1.0);
        let k = (x.floor() as u32 + (rng.gen::<f64>() < x.fract()) as u32).min(*n);
        *n -= k;
        perdus += k;
    }
    f.retain(|_, n| *n > 0);
    perdus
}

/// Combat naval ; rend true si `a` l'emporte. `appui` : batteries de `b`.
fn combat(a: &mut Flotte, b: &mut Flotte, appui: f64, rng: &mut impl Rng) -> (bool, u32, u32) {
    let fa = puissance(a) * rng.gen_range(0.85..1.15);
    let fb = (puissance(b) + appui) * rng.gen_range(0.85..1.15);
    if fb <= 0.0 {
        return (true, 0, 0);
    }
    let gagne = fa > fb;
    let r = fa.min(fb) / fa.max(fb).max(1e-9);
    // Combat serre : lourdes pertes des deux cotes ; ecrasant : le vainqueur
    // ne perd presque rien.
    let (vainqueur, vaincu) = (0.45 * r, 0.65 + 0.25 * (1.0 - r));
    let pa = couler(a, if gagne { vainqueur } else { vaincu }, rng);
    let pb = couler(b, if gagne { vaincu } else { vainqueur }, rng);
    (gagne, pa, pb)
}

fn batteries(m: &Monde, pid: u32) -> f64 {
    m.pays.get(&pid).and_then(|p| p.nb_bat.get("batterie_cotiere")).copied().unwrap_or(0) as f64 * BATTERIE
}

/// Remplace la flotte au port de `pid` par `f`.
fn ranger(m: &mut Monde, pid: u32, f: &Flotte) {
    if let Some(p) = m.pays.get_mut(&pid) {
        p.materiel.retain(|t, _| !est_navire(t));
        p.materiel.extend(f.iter().map(|(t, n)| (t.clone(), *n)));
    }
}

fn rentrer(m: &mut Monde, b: &Blocus) {
    if let Some(p) = m.pays.get_mut(&b.de) {
        crate::armee::ajouter(p, &b.flotte);
    }
}

/// Port (ou a defaut cote) vise, et case de mer ou la flotte se poste.
fn mouillage(m: &Monde, de: u32, contre: u32) -> Result<(usize, i64), String> {
    let (depart, _) = crate::armee::base_proche(m, de, "port", m.pays[&contre].capitale).ok_or("Il faut un chantier naval pour envoyer une flotte.")?;
    let cotes = |port: bool| {
        (0..m.cases.len())
            .filter(|&i| m.cases[i].proprio == Some(contre) && (!port || m.cases[i].bat.as_deref() == Some("port")) && m.est_cote(i))
            .min_by_key(|&i| (m.distance(i, depart), i))
    };
    let vise = cotes(true).or_else(|| cotes(false)).ok_or("Ce pays n'a pas de côte : impossible de le bloquer.")?;
    let mer = m
        .rayon(vise, m.portee(2.0).max(2))
        .into_iter()
        .filter(|&i| !est_terre(m.cases[i].terrain) && m.cases[i].terrain != T_NEANT)
        .max_by_key(|&i| (m.voisins(i).iter().filter(|&&v| !est_terre(m.cases[v].terrain)).count(), m.distance(i, vise), i))
        .ok_or("Ce pays n'a pas de côte : impossible de le bloquer.")?;
    Ok((mer, m.distance(depart, mer)))
}

pub fn commande(m: &mut Monde, pid: u32, cmd: &Value) -> Result<String, String> {
    let cible = cmd.get("pays").and_then(|v| v.as_u64()).ok_or("Pays manquant.")? as u32;
    match cmd.get("action").and_then(|v| v.as_str()).unwrap_or("") {
        "blocus" => {
            if !m.pays.contains_key(&cible) || !m.en_guerre(pid, cible) {
                return Err("Un blocus est un acte de guerre : déclarez d'abord la guerre.".into());
            }
            if m.blocus.iter().any(|b| b.de == pid && b.contre == cible) {
                return Err("Votre flotte est déjà en route ou sur place.".into());
            }
            let part = cmd.get("part").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.05, 1.0);
            let mut flotte = flotte_au_port(&m.pays[&pid]);
            for n in flotte.values_mut() {
                *n = (*n as f64 * part).ceil() as u32;
            }
            if flotte.is_empty() {
                return Err("Aucun navire de guerre au port : produisez des frégates ou des destroyers.".into());
            }
            let (case, d) = mouillage(m, pid, cible)?;
            crate::equilibre::viser(m, pid, Some(cible), chrono::Utc::now().timestamp())?;
            let vitesse = flotte.keys().filter_map(|t| unite(t)).map(|u| u.vitesse).fold(f64::MAX, f64::min) * 4.0 * m.echelle();
            let duree = (d as f64 / vitesse * 60.0).clamp(30.0, 900.0);
            for (t, n) in &flotte {
                crate::armee::retirer(m.pays.get_mut(&pid).unwrap(), t, *n);
            }
            let n = navires(&flotte);
            let id = m.nouvel_id();
            m.blocus.push(Blocus { id, de: pid, contre: cible, flotte, case, arrivee: m.temps + duree, actif: false, depuis: chrono::Utc::now().timestamp() });
            let nom = m.nom_pays(pid);
            m.attaque(cible, format!("Une flotte de {} approche de vos côtes pour bloquer vos ports !", nom), Some(case));
            Ok(format!("{} navires prennent la mer : arrivée dans {} min.", n, (duree / 60.0).ceil()))
        }
        "blocus_lever" => {
            let k = m.blocus.iter().position(|b| b.de == pid && b.contre == cible).ok_or("Vous ne bloquez pas ce pays.")?;
            let b = m.blocus.remove(k);
            rentrer(m, &b);
            let (na, nc) = (m.nom_pays(pid), m.nom_pays(cible));
            if b.actif {
                m.evenement(Some(cible), "diplomatie", format!("{} lève le blocus de vos ports.", na), None);
            }
            Ok(format!("Votre flotte rentre au port : {} n'est plus bloqué.", nc))
        }
        // `pays` : le proprietaire de la flotte a chasser.
        "blocus_briser" => {
            let k = m
                .blocus
                .iter()
                .position(|b| b.de == cible && b.actif && (b.contre == pid || (m.meme_bloc(b.contre, pid) && m.en_guerre(pid, cible))))
                .ok_or("Aucune flotte de ce pays ne bloque vos ports.")?;
            let mut mienne = flotte_au_port(&m.pays[&pid]);
            let appui = if m.blocus[k].contre == pid { batteries(m, pid) } else { 0.0 };
            if mienne.is_empty() && appui <= 0.0 {
                return Err("Il faut des navires ou une batterie côtière pour chasser cette flotte. Un missile antinavire peut aussi la couler.".into());
            }
            let mut b = m.blocus.remove(k);
            let mut rng = rand::thread_rng();
            // La flotte du blocus se defend.
            let (tient, pb, pa) = combat(&mut b.flotte, &mut mienne, appui, &mut rng);
            ranger(m, pid, &mienne);
            let (na, ne) = (m.nom_pays(pid), m.nom_pays(cible));
            m.effets.push(Effet { genre: "bombardement".into(), case: b.case, rayon: 0 });
            if tient && !b.flotte.is_empty() {
                let case = b.case;
                m.blocus.push(b);
                m.evenement(Some(cible), "victoire", format!("Votre flotte repousse {} et maintient le blocus ({} navires perdus, {} coulés).", na, pb, pa), Some(case));
                return Ok(format!("Combat perdu : {} navires perdus, {} ennemis coulés. Le blocus tient.", pa, pb));
            }
            let (case, contre) = (b.case, b.contre);
            rentrer(m, &b);
            m.evenement(Some(cible), "alerte", format!("{} brise votre blocus : {} navires perdus, les autres rentrent.", na, pb), Some(case));
            if contre != pid {
                m.evenement(Some(contre), "victoire", format!("{} chasse la flotte de {} : vos ports sont libres !", na, ne), Some(case));
            }
            crate::opinion::victoire(m, pid, 5.0);
            Ok(format!("Blocus brisé ! {} navires ennemis coulés, {} perdus.", pb, pa))
        }
        _ => Err("Ordre inconnu.".into()),
    }
}

pub fn evoluer(m: &mut Monde) {
    if m.blocus.is_empty() {
        return;
    }
    let mut rng = rand::thread_rng();
    for mut b in std::mem::take(&mut m.blocus) {
        let vivants = [b.de, b.contre].iter().all(|x| m.pays.get(x).map(|p| !p.elimine).unwrap_or(false));
        if !vivants || !m.en_guerre(b.de, b.contre) || b.flotte.is_empty() {
            rentrer(m, &b);
            continue;
        }
        if !b.actif && m.temps >= b.arrivee {
            let mut defense = flotte_au_port(&m.pays[&b.contre]);
            let seul = defense.is_empty();
            let appui = batteries(m, b.contre);
            let (gagne, pa, pd) = combat(&mut b.flotte, &mut defense, appui, &mut rng);
            ranger(m, b.contre, &defense);
            let (na, nd) = (m.nom_pays(b.de), m.nom_pays(b.contre));
            if !seul || appui > 0.0 {
                m.effets.push(Effet { genre: "bombardement".into(), case: b.case, rayon: 0 });
            }
            if !gagne || b.flotte.is_empty() {
                m.evenement(Some(b.contre), "victoire", format!("Votre marine repousse la flotte de {} : {} navires coulés, {} perdus.", na, pa, pd), Some(b.case));
                m.evenement(Some(b.de), "alerte", format!("Votre flotte est repoussée devant {} : {} navires perdus.", nd, pa), Some(b.case));
                crate::opinion::victoire(m, b.contre, 5.0);
                rentrer(m, &b);
                continue;
            }
            b.actif = true;
            // Les bateaux de troupes du pays bloque font demi-tour.
            for a in m.attaques.values_mut().filter(|a| a.de == b.contre && a.bateau.is_some()) {
                if let Some(p) = m.pays.get_mut(&a.de) {
                    p.troupes += a.troupes;
                }
                a.troupes = 0.0;
            }
            m.attaques.retain(|_, a| a.troupes >= 1.0 || a.bateau.is_none());
            m.evenement(None, "guerre", format!("{} impose un blocus maritime à {}.", na, nd), Some(b.case));
            m.attaque(b.contre, format!("La flotte de {} bloque vos ports : commerce et débarquements coupés. Chassez-la (Diplomatie, Guerres).", na), Some(b.case));
        }
        m.blocus.push(b);
    }
}

/// Flotte ennemie de `pid` stationnee pres de la case `cible`.
pub fn flotte_ennemie(m: &Monde, pid: u32, cible: usize) -> Option<u32> {
    if m.blocus.is_empty() || est_terre(m.cases[cible].terrain) {
        return None;
    }
    let r = m.portee(1.0);
    m.blocus.iter().find(|b| m.en_guerre(pid, b.de) && m.distance(b.case, cible) <= r).map(|b| b.id)
}

/// Un missile antinavire frappe la flotte : un ou deux navires coules.
pub fn missile(m: &mut Monde, pid: u32, id: u32, genre: &str, rng: &mut impl Rng) {
    let Some(k) = m.blocus.iter().position(|b| b.id == id) else { return };
    let rapide = matches!(genre, "oniks" | "brahmos" | "zircon");
    let (de, case) = (m.blocus[k].de, m.blocus[k].case);
    if rng.gen::<f64>() >= if rapide { 0.85 } else { 0.7 } {
        m.evenement(Some(pid), "alerte", "Votre missile antinavire a manqué la flotte.".into(), Some(case));
        return;
    }
    let f = &mut m.blocus[k].flotte;
    let types: Vec<String> = f.keys().cloned().collect();
    if types.is_empty() {
        return;
    }
    let t = types[rng.gen_range(0..types.len())].clone();
    let n = f.get_mut(&t).unwrap();
    *n -= 1;
    if *n == 0 {
        f.remove(&t);
    }
    let vide = f.is_empty();
    let quoi = unite(&t).map(|u| u.nom).unwrap_or("Navire");
    let na = m.nom_pays(pid);
    m.evenement(Some(pid), "victoire", format!("{} coulé devant vos côtes !", quoi), Some(case));
    m.evenement(Some(de), "alerte", format!("Un missile de {} coule votre {}.", na, quoi), Some(case));
    if vide {
        m.blocus.remove(k);
        m.evenement(Some(pid), "victoire", "La flotte ennemie est détruite : les ports sont libres !".into(), Some(case));
    }
}

/// Public : qui bloque qui, avec combien de navires.
pub fn vue(m: &Monde) -> Value {
    json!(m
        .blocus
        .iter()
        .map(|b| json!({ "id": b.id, "de": b.de, "contre": b.contre, "case": b.case, "actif": b.actif, "reste": (b.arrivee - m.temps).max(0.0).round(),
            "navires": navires(&b.flotte), "depuis": b.depuis }))
        .collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, joueur, BASE_ID};
    use crate::jeu::{self, Regles};

    const REGLES: Regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };

    fn cmd(m: &mut Monde, qui: i64, v: Value) -> Result<String, String> {
        jeu::commande(m, &joueur(BASE_ID - qui), &v, &REGLES)
    }

    fn port(m: &mut Monde, pid: u32) {
        let i = (0..m.cases.len()).filter(|&i| m.est_cote(i) && (m.cases[i].proprio.is_none() || m.cases[i].proprio == Some(pid)) && m.cases[i].bat.is_none()).min_by_key(|&i| m.distance(i, m.pays[&pid].capitale)).unwrap();
        m.cases[i].proprio = Some(pid);
        m.cases[i].bat = Some("port".into());
        m.cases[i].niv = 1;
    }

    fn bloquer() -> (Monde, u32, u32) {
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 3, &REGLES);
        let id = |m: &Monde, k| jeu::pays_du_joueur(m, BASE_ID - k).unwrap();
        let (a, b, c) = (id(&m, 0), id(&m, 1), id(&m, 2));
        port(&mut m, a);
        port(&mut m, b);
        m.pays.get_mut(&a).unwrap().influence = 100.0;
        m.pays.get_mut(&a).unwrap().materiel.insert("destroyer".into(), 10);
        m.pays.get_mut(&b).unwrap().materiel.insert("fregate".into(), 1);
        crate::diplomatie::signer_accord(&mut m, b, c).unwrap();
        assert!(jeu::bilans(&m)[&b].commerce > 0.0);
        assert!(cmd(&mut m, 0, json!({"action": "blocus", "pays": b})).is_err(), "pas en guerre");
        cmd(&mut m, 0, json!({"action": "guerre", "pays": b})).unwrap();
        cmd(&mut m, 0, json!({"action": "blocus", "pays": b, "part": 1})).unwrap();
        assert!(!m.pays[&a].materiel.contains_key("destroyer"), "les navires sont en mer");
        assert!(bloque(&m, b).is_none(), "encore en route");
        m.temps += 1000.0;
        evoluer(&mut m);
        assert!(bloque(&m, b).is_some());
        (m, a, b)
    }

    #[test]
    fn le_blocus_coupe_le_commerce_et_les_debarquements() {
        let (mut m, a, b) = bloquer();
        assert_eq!(jeu::bilans(&m)[&b].commerce, 0.0);
        assert!(crate::strategie::mods(&m, &m.pays[&b]).opinion.iter().any(|x| x.1 == OPINION));
        assert!(cmd(&mut m, 1, json!({"action": "blocus_briser", "pays": a})).is_err() || bloque(&m, b).is_some());
        // Une grosse flotte brise le blocus.
        m.pays.get_mut(&b).unwrap().materiel.insert("destroyer".into(), 100);
        cmd(&mut m, 1, json!({"action": "blocus_briser", "pays": a})).unwrap();
        assert!(bloque(&m, b).is_none());
        assert!(m.pays[&b].materiel["destroyer"] > 80, "victoire ecrasante, peu de pertes");
        assert!(jeu::bilans(&m)[&b].commerce > 0.0);
    }

    #[test]
    fn fin_de_guerre_et_missiles() {
        let (mut m, a, b) = bloquer();
        let (id, case) = (m.blocus[0].id, m.blocus[0].case);
        assert_eq!(flotte_ennemie(&m, b, case), Some(id));
        let n = navires(&m.blocus[0].flotte);
        // Tir reel depuis une batterie cotiere, jusqu'a l'impact.
        let cote = (0..m.cases.len()).filter(|&i| m.est_cote(i) && m.cases[i].bat.is_none()).min_by_key(|&i| m.distance(i, case)).unwrap();
        m.cases[cote].proprio = Some(b);
        m.cases[cote].bat = Some("batterie_cotiere".into());
        m.cases[cote].niv = 1;
        jeu::bilans(&m);
        m.pays.get_mut(&b).unwrap().nb_bat.insert("batterie_cotiere".into(), 1);
        m.pays.get_mut(&b).unwrap().materiel.insert("exocet".into(), 30);
        let tir = json!({"action": "missile", "genre": "exocet", "cible": case, "ogive": "conventionnelle"});
        for _ in 0..3 {
            cmd(&mut m, 1, tir.clone()).unwrap();
        }
        assert_eq!(m.missiles.len(), 3);
        for _ in 0..400 {
            jeu::tick(&mut m, 1.0);
        }
        assert!(m.missiles.is_empty());
        assert!(m.evenements.iter().any(|e| e.texte.contains("devant vos côtes") || e.texte.contains("manqué la flotte")), "le missile atteint la flotte");
        let mut rng = rand::thread_rng();
        for _ in 0..12 {
            missile(&mut m, b, id, "exocet", &mut rng);
        }
        assert!(m.blocus.is_empty() || navires(&m.blocus[0].flotte) < n);
        m.relations.clear();
        let reste = m.blocus.first().map(|x| navires(&x.flotte)).unwrap_or(0);
        evoluer(&mut m);
        assert!(m.blocus.is_empty());
        assert_eq!(navires(&flotte_au_port(&m.pays[&a])), reste, "la flotte rentre");
    }
}
