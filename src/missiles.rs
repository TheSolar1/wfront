// ══════════════════════════════════════════════════════════════════
// missiles.rs — Arsenal de missiles, lanceurs, ogives et interception
//
// Chaque missile (defs::UNITES, domaine « missile ») a une classe et des
// lanceurs possibles, comme dans la realite :
//   - silos et batteries cotieres (batiments fixes),
//   - lanceurs mobiles (HIMARS, Iskander, TEL strategique, sol-air) a
//     deployer sur une case : quelques minutes d'installation,
//   - navires et sous-marins (depuis un chantier naval, rayon de la flotte),
//   - avions (depuis une base aerienne, rayon de l'avion).
// On choisit l'ogive : conventionnelle, sous-munitions, penetrante,
// thermobarique, ou nucleaire (technologie finale).
// Le defenseur abat les missiles avec ses intercepteurs en stock (Tamir,
// Patriot, Aster, S-400, THAAD, SM-3, GBI) s'ils couvrent la cible.
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::monde::*;
use rand::Rng;
use serde::Serialize;

#[derive(Serialize)]
pub struct MissileDef {
    pub id: &'static str,
    /// tactique, croisiere, antinavire, balistique, icbm, hypersonique, intercepteur.
    pub classe: &'static str,
    /// silo, cotiere, navire, sous_marin, avion, bombardier, ou un lanceur
    /// mobile (himars, tel_iskander, tel_strategique) ; pour un intercepteur :
    /// defense_aa, lanceur_sol_air, site_antimissile, navire.
    pub lanceurs: &'static [&'static str],
    /// Rayon d'impact (cases de reference).
    pub rayon: f64,
    /// Niveaux de batiment detruits a l'impact.
    pub degats_bat: u8,
    /// Peut porter une ogive nucleaire.
    pub nucleaire: bool,
    /// Coule des navires quand il frappe une cote.
    pub antinavire: bool,
    /// Intercepteur : chances d'abattre chaque classe.
    pub pk: &'static [(&'static str, f64)],
}

const fn mis(id: &'static str, classe: &'static str, lanceurs: &'static [&'static str], rayon: f64, degats_bat: u8, nucleaire: bool, antinavire: bool) -> MissileDef {
    MissileDef { id, classe, lanceurs, rayon, degats_bat, nucleaire, antinavire, pk: &[] }
}
const fn inter(id: &'static str, lanceurs: &'static [&'static str], pk: &'static [(&'static str, f64)]) -> MissileDef {
    MissileDef { id, classe: "intercepteur", lanceurs, rayon: 0.0, degats_bat: 0, nucleaire: false, antinavire: false, pk }
}

pub const MISSILES: &[MissileDef] = &[
    mis("gmlrs", "tactique", &["himars"], 0.34, 1, false, false),
    mis("atacms", "tactique", &["himars"], 0.34, 1, false, false),
    mis("iskander", "tactique", &["tel_iskander"], 0.5, 2, false, false),
    mis("missile_croisiere", "croisiere", &["silo", "navire", "sous_marin"], 0.34, 1, false, false),
    mis("scalp", "croisiere", &["avion"], 0.34, 2, false, false),
    mis("kalibr", "croisiere", &["navire", "sous_marin", "tel_iskander"], 0.34, 1, false, false),
    mis("kh101", "croisiere", &["bombardier"], 0.34, 1, false, false),
    mis("exocet", "antinavire", &["navire", "avion", "cotiere"], 0.34, 1, false, true),
    mis("harpoon", "antinavire", &["navire", "sous_marin", "avion", "cotiere"], 0.34, 1, false, true),
    mis("oniks", "antinavire", &["navire", "sous_marin", "cotiere"], 0.34, 1, false, true),
    mis("brahmos", "antinavire", &["navire", "avion", "cotiere"], 0.34, 1, false, true),
    mis("missile_balistique", "balistique", &["silo", "tel_strategique"], 1.0, 2, true, false),
    mis("df26", "balistique", &["silo", "tel_strategique"], 1.0, 2, true, false),
    mis("minuteman", "icbm", &["silo"], 1.0, 3, true, false),
    mis("yars", "icbm", &["silo", "tel_strategique"], 1.0, 3, true, false),
    mis("trident", "icbm", &["sous_marin"], 1.0, 3, true, false),
    mis("m51", "icbm", &["sous_marin"], 1.0, 3, true, false),
    mis("missile_nucleaire", "icbm", &["silo", "sous_marin", "bombardier"], 1.0, 3, true, false),
    mis("kinzhal", "hypersonique", &["avion"], 0.67, 2, false, false),
    mis("zircon", "hypersonique", &["navire", "sous_marin"], 0.67, 2, false, true),
    mis("df17", "hypersonique", &["tel_strategique"], 0.67, 2, true, false),
    mis("avangard", "hypersonique", &["silo"], 1.0, 3, true, false),
    inter("tamir", &["defense_aa", "lanceur_sol_air"], &[("tactique", 0.85), ("croisiere", 0.5), ("antinavire", 0.3)]),
    inter("pac3", &["defense_aa", "lanceur_sol_air"], &[("tactique", 0.8), ("croisiere", 0.8), ("antinavire", 0.6), ("balistique", 0.55), ("hypersonique", 0.1)]),
    inter("aster30", &["defense_aa", "lanceur_sol_air"], &[("tactique", 0.7), ("croisiere", 0.85), ("antinavire", 0.8), ("balistique", 0.45), ("hypersonique", 0.1)]),
    inter("s400", &["defense_aa", "lanceur_sol_air"], &[("tactique", 0.7), ("croisiere", 0.75), ("antinavire", 0.65), ("balistique", 0.5), ("hypersonique", 0.15)]),
    inter("thaad", &["site_antimissile", "lanceur_sol_air"], &[("tactique", 0.5), ("balistique", 0.85), ("hypersonique", 0.3), ("icbm", 0.15)]),
    inter("sm3", &["navire"], &[("balistique", 0.8), ("hypersonique", 0.25), ("icbm", 0.4)]),
    inter("gbi", &["site_antimissile"], &[("balistique", 0.5), ("icbm", 0.55)]),
];

/// Ogives : (id, nom, supplement de cout en part du prix en credits).
pub const OGIVES: &[(&str, &str, f64, &str)] = &[
    ("conventionnelle", "Conventionnelle", 0.0, "Explosif classique."),
    ("sous_munitions", "Sous-munitions", 0.2, "Des centaines de petites bombes : zone plus large, ravage les troupes, abîme peu les bâtiments."),
    ("penetrante", "Pénétrante", 0.3, "Perce le béton : détruit bâtiments, bunkers, silos et lanceurs, mais tue moins."),
    ("thermobarique", "Thermobarique", 0.25, "Onde de choc et chaleur : terrible pour les troupes et la population de la case visée."),
    ("nucleaire", "Nucléaire", 0.0, "Charge nucléaire (technologie finale) : uranium, plutonium ou ogives fabriquées."),
];

/// Lanceurs mobiles : (unite, temps d'installation en s de jeu).
pub const MOBILES: &[(&str, f64)] = &[("himars", 60.0), ("tel_iskander", 120.0), ("tel_strategique", 300.0), ("lanceur_sol_air", 180.0)];
/// Rayon d'action de la flotte depuis un chantier naval (cases de reference).
pub const RAYON_FLOTTE: f64 = 10.0;
/// Rayon d'action des sous-marins depuis un chantier naval.
pub const RAYON_SOUS_MARINS: f64 = 25.0;

pub fn def(id: &str) -> Option<&'static MissileDef> {
    MISSILES.iter().find(|d| d.id == id)
}

pub fn nom_lanceur(l: &str) -> &'static str {
    match l {
        "silo" => "silo",
        "cotiere" => "batterie côtière",
        "navire" => "navire (chantier naval)",
        "sous_marin" => "sous-marin",
        "avion" => "avion (base aérienne)",
        "bombardier" => "bombardier",
        "defense_aa" => "batterie sol-air",
        "site_antimissile" => "site antimissile",
        x => unite(x).map(|u| u.nom).unwrap_or("lanceur"),
    }
}

fn a_materiel(p: &Pays, ids: &[&str]) -> bool {
    p.materiel.iter().any(|(t, &n)| n > 0 && ids.contains(&famille(t)))
}

const NAVIRES_SURFACE: [&str; 3] = ["fregate", "destroyer", "porte_avions"];
const AVIONS_PORTEURS: [&str; 4] = ["chasseur", "chasseur_furtif", "bombardier", "drone"];

/// Lanceurs deployes et prets d'un genre.
fn mobiles_prets<'a>(m: &'a Monde, p: &'a Pays, genre: &'a str) -> impl Iterator<Item = usize> + 'a {
    p.lanceurs.iter().filter(move |l| l.genre == genre && l.pret <= m.temps).map(|l| l.case)
}

/// Meilleur point de depart pour tirer `id` sur `cible` : (case, distance,
/// lanceur), ou l'explication de ce qui manque.
pub fn depart(m: &Monde, pid: u32, id: &str, cible: usize) -> Result<(usize, f64, &'static str), String> {
    let ud = unite(id).ok_or("Missile inconnu.")?;
    let md = def(id).ok_or("Missile inconnu.")?;
    let p = m.pays.get(&pid).ok_or("Pays introuvable.")?;
    let e = m.echelle();
    let portee = ud.portee * e * if crate::satellites::a(m, pid, "guidage") { 1.25 } else { 1.0 };
    let mut best: Option<(usize, f64, &'static str)> = None;
    let garder = |c: usize, d: f64, l: &'static str, max: f64, best: &mut Option<(usize, f64, &'static str)>| {
        if d <= max && best.map(|b| d < b.1).unwrap_or(true) {
            *best = Some((c, d, l));
        }
    };
    for &l in md.lanceurs {
        match l {
            "silo" | "cotiere" => {
                let bat = if l == "silo" { "silo" } else { "batterie_cotiere" };
                if let Some((c, d)) = crate::armee::base_proche(m, pid, bat, cible) {
                    garder(c, d as f64, l, portee, &mut best);
                }
            }
            "navire" | "sous_marin" => {
                let ok = if l == "navire" { a_materiel(p, &NAVIRES_SURFACE) } else { a_materiel(p, &["sous_marin"]) };
                let rayon = if l == "navire" { RAYON_FLOTTE } else { RAYON_SOUS_MARINS } * e;
                if ok {
                    if let Some((c, d)) = crate::armee::base_proche(m, pid, "port", cible) {
                        // Le navire s'avance : seule la distance au-dela de son rayon compte.
                        garder(c, (d as f64 - rayon).max(1.0), l, portee, &mut best);
                    }
                }
            }
            "avion" | "bombardier" => {
                let types: &[&str] = if l == "avion" { &AVIONS_PORTEURS } else { &["bombardier"] };
                let rayon = p.materiel.iter().filter(|(t, &n)| n > 0 && types.contains(&famille(t))).filter_map(|(t, _)| unite(t)).map(|u| u.portee).fold(0.0, f64::max) * e;
                if rayon > 0.0 {
                    if let Some((c, d)) = crate::armee::base_proche(m, pid, "aeroport", cible) {
                        garder(c, (d as f64 - rayon).max(1.0), l, portee, &mut best);
                    }
                }
            }
            mobile => {
                for c in mobiles_prets(m, p, mobile) {
                    garder(c, m.distance(c, cible) as f64, l, portee, &mut best);
                }
            }
        }
    }
    best.ok_or_else(|| {
        let liste: Vec<&str> = md.lanceurs.iter().map(|l| nom_lanceur(l)).collect();
        format!("{} hors de portée ({} cases) : il faut un lanceur ({}) assez proche.", ud.nom, portee.round(), liste.join(", "))
    })
}

/// Commande « deployer » : installe un lanceur mobile sur une de vos cases.
pub fn deployer(m: &mut Monde, pid: u32, genre: &str, case: usize) -> Result<String, String> {
    let &(_, delai) = MOBILES.iter().find(|x| x.0 == genre).ok_or("Lanceur inconnu.")?;
    let c = m.cases.get(case).ok_or("Case invalide.")?;
    if c.proprio != Some(pid) || !est_terre(c.terrain) {
        return Err("Déployez le lanceur sur une case de terre à vous.".into());
    }
    let temps = m.temps;
    let id = m.nouvel_id();
    let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
    if !crate::armee::retirer(p, genre, 1) {
        return Err(format!("Aucun {} en réserve : produisez-en à l'usine de blindés.", unite(genre).map(|u| u.nom).unwrap_or(genre)));
    }
    p.lanceurs.push(Lanceur { id, genre: genre.to_string(), case, pret: temps + delai });
    Ok(format!("{} en cours d'installation : opérationnel dans {} min.", unite(genre).map(|u| u.nom).unwrap_or(genre), (delai / 60.0).round()))
}

/// Commande « replier » : le lanceur rentre dans la reserve.
pub fn replier(m: &mut Monde, pid: u32, id: u32) -> Result<String, String> {
    let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
    let k = p.lanceurs.iter().position(|l| l.id == id).ok_or("Lanceur introuvable.")?;
    let l = p.lanceurs.remove(k);
    *p.materiel.entry(l.genre.clone()).or_insert(0) += 1;
    Ok(format!("{} replié dans la réserve.", unite(&l.genre).map(|u| u.nom).unwrap_or("Lanceur")))
}

/// Lanceurs perdus avec leur case (conquise, irradiee).
pub fn evoluer(m: &mut Monde) {
    let cases = &m.cases;
    let mut pertes: Vec<(u32, String, usize)> = Vec::new();
    for p in m.pays.values_mut() {
        p.lanceurs.retain(|l| {
            let ok = cases.get(l.case).map(|c| c.proprio == Some(p.id)).unwrap_or(false);
            if !ok {
                pertes.push((p.id, l.genre.clone(), l.case));
            }
            ok
        });
    }
    for (pid, g, c) in pertes {
        m.evenement(Some(pid), "alerte", format!("{} perdu : sa position est tombée.", unite(&g).map(|u| u.nom).unwrap_or("Lanceur")), Some(c));
    }
}

/// Une frappe sur `zone` detruit les lanceurs mobiles qui s'y trouvent.
pub fn frapper_lanceurs(m: &mut Monde, zone: &[usize], chance: f64, rng: &mut impl Rng) {
    let mut detruits: Vec<(u32, String, usize)> = Vec::new();
    for p in m.pays.values_mut() {
        p.lanceurs.retain(|l| {
            if zone.contains(&l.case) && rng.gen::<f64>() < chance {
                detruits.push((p.id, l.genre.clone(), l.case));
                false
            } else {
                true
            }
        });
    }
    for (pid, g, c) in detruits {
        m.evenement(Some(pid), "alerte", format!("{} détruit par une frappe.", unite(&g).map(|u| u.nom).unwrap_or("Lanceur")), Some(c));
    }
}

/// Un intercepteur `iid` du pays `d` couvre-t-il la case `cible` ?
fn couvre(m: &Monde, d: u32, iid: &str, cible: usize) -> bool {
    let (Some(p), Some(ud), Some(md)) = (m.pays.get(&d), unite(iid), def(iid)) else { return false };
    let rayon = m.portee(ud.portee.min(9999.0));
    for &l in md.lanceurs {
        let ok = match l {
            "defense_aa" | "site_antimissile" => {
                if ud.portee > 900.0 {
                    crate::armee::base_proche(m, d, l, cible).is_some()
                } else {
                    crate::armee::base_proche(m, d, l, cible).map(|(_, dist)| dist <= rayon).unwrap_or(false)
                }
            }
            "navire" => a_materiel(p, &NAVIRES_SURFACE) && crate::armee::base_proche(m, d, "port", cible).map(|(_, dist)| dist as f64 <= m.portee(RAYON_FLOTTE) as f64 + rayon as f64).unwrap_or(false),
            mobile => mobiles_prets(m, p, mobile).any(|c| m.distance(c, cible) <= rayon),
        };
        if ok {
            return true;
        }
    }
    false
}

/// Tirs d'interception du defenseur (deux tirs au plus : tirer, observer,
/// tirer). Rend le nom de l'intercepteur qui a abattu le missile.
pub fn intercepter(m: &mut Monde, pid: u32, d: u32, missile: &str, cible: usize, rng: &mut impl Rng) -> Option<&'static str> {
    let classe = def(missile).map(|x| x.classe).unwrap_or("croisiere");
    // Satellites : un tir de plus pour qui est prevenu, un missile guide
    // depuis l'espace est plus dur a abattre.
    let essais = if crate::satellites::a(m, d, "alerte") { 3 } else { 2 };
    let precision = if crate::satellites::a(m, pid, "guidage") { 0.7 } else { 1.0 };
    for _ in 0..essais {
        // Le meilleur intercepteur disponible qui couvre la cible.
        let choix = MISSILES
            .iter()
            .filter(|x| x.classe == "intercepteur")
            .filter_map(|x| x.pk.iter().find(|(c, _)| *c == classe).map(|&(_, pk)| (x.id, pk)))
            .filter(|(id, _)| m.pays.get(&d).map(|p| p.materiel.get(*id).copied().unwrap_or(0) > 0).unwrap_or(false))
            .filter(|(id, _)| couvre(m, d, id, cible))
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        let Some((iid, pk)) = choix else { return None };
        crate::armee::retirer(m.pays.get_mut(&d).unwrap(), iid, 1);
        if rng.gen::<f64>() < pk * precision {
            return unite(iid).map(|u| u.nom);
        }
    }
    None
}

/// Les anciennes defenses (batteries sol-air, radars fabriques) sont moins
/// efficaces contre les missiles rapides.
pub fn facteur_ancienne_defense(missile: &str) -> f64 {
    match def(missile).map(|x| x.classe).unwrap_or("croisiere") {
        "balistique" => 0.5,
        "icbm" => 0.25,
        "hypersonique" => 0.15,
        _ => 1.0,
    }
}

/// Un missile antinavire touche une cote : il coule un navire ennemi proche.
pub fn couler(m: &mut Monde, pid: u32, d: u32, missile: &str, cible: usize, rng: &mut impl Rng) -> Option<&'static str> {
    if !def(missile).map(|x| x.antinavire).unwrap_or(false) || !m.est_cote(cible) {
        return None;
    }
    let chance = if matches!(missile, "oniks" | "brahmos" | "zircon") { 0.85 } else { 0.7 };
    if rng.gen::<f64>() >= chance {
        return None;
    }
    let p = m.pays.get_mut(&d)?;
    let types: Vec<String> = p
        .materiel
        .iter()
        .filter(|(t, &n)| n > 0 && unite(t).map(|u| u.domaine == DOM_MER).unwrap_or(false))
        .map(|(t, _)| t.clone())
        .collect();
    if types.is_empty() {
        return None;
    }
    let t = types[rng.gen_range(0..types.len())].clone();
    crate::armee::retirer(p, &t, 1);
    if let Some(a) = m.pays.get_mut(&pid) {
        a.stats.unites_detruites += 1.0;
    }
    unite(&t).map(|u| u.nom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modeles_reels_coherents() {
        for (id, f) in FAMILLES {
            let (u, g) = (unite(id).unwrap(), unite(f).unwrap());
            assert_eq!((u.domaine, u.batiment), (g.domaine, g.batiment), "{}", id);
            assert!(tech(u.tech).is_some(), "{}", id);
        }
        // Un Rafale porte des missiles comme n'importe quel chasseur.
        let mut m = Monde::generer(40, 30, 3);
        crate::essais::fonder(&mut m, 1, &crate::jeu::Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 });
        let p = m.pays.values_mut().next().unwrap();
        assert!(!a_materiel(p, &AVIONS_PORTEURS));
        p.materiel.insert("rafale".into(), 1);
        assert!(a_materiel(p, &AVIONS_PORTEURS));
    }

    #[test]
    fn catalogue_coherent() {
        for d in MISSILES {
            let u = unite(d.id).unwrap_or_else(|| panic!("unite manquante : {}", d.id));
            assert_eq!(u.domaine, DOM_MISSILE, "{}", d.id);
            assert!(!d.lanceurs.is_empty(), "{}", d.id);
            for l in d.lanceurs {
                let connu = matches!(*l, "silo" | "cotiere" | "navire" | "sous_marin" | "avion" | "bombardier" | "defense_aa" | "site_antimissile")
                    || MOBILES.iter().any(|x| x.0 == *l);
                assert!(connu, "lanceur inconnu {} pour {}", l, d.id);
            }
            if !u.batiment.is_empty() {
                assert!(bat(u.batiment).is_some(), "batiment {} de {}", u.batiment, d.id);
            }
            assert!(u.tech.is_empty() || tech(u.tech).is_some(), "tech {} de {}", u.tech, d.id);
        }
        for u in UNITES.iter().filter(|u| u.domaine == DOM_MISSILE) {
            assert!(def(u.id).is_some(), "missile sans fiche : {}", u.id);
        }
        for (l, _) in MOBILES {
            assert_eq!(unite(l).map(|u| u.domaine), Some(DOM_LANCEUR));
        }
    }
}
