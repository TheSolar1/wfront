// ══════════════════════════════════════════════════════════════════
// armee.rs — Une seule armee : les soldats, et leur materiel
//
// Les soldats (habitants formes a la caserne) sont la seule armee : ils
// annexent et attaquent par clic droit (front.rs). Chars, artillerie,
// avions, navires et missiles sont du materiel national, produit dans
// les batiments militaires ou achete au marche. Le materiel a besoin d'un
// equipage pris parmi les soldats ; equipe, il multiplie la force des
// soldats en attaque et en defense. Les avions font des raids, les navires
// allongent la portee des debarquements, les missiles partent d'un silo
// ou d'un bombardier.
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::monde::*;
use std::collections::BTreeMap;

/// Soldats necessaires pour servir une unite de materiel.
pub fn equipage(id: &str) -> f64 {
    match id {
        "infanterie" => 10.0,
        "forces_speciales" => 5.0,
        "exosoldat" => 2.0,
        "androide" => 0.0,
        "blinde_leger" | "char" | "dca_mobile" | "bombardier" => 4.0,
        "artillerie" => 6.0,
        "chasseur" | "chasseur_furtif" => 1.0,
        "helicoptere" => 2.0,
        "drone" => 0.0,
        "fregate" | "sous_marin" => 40.0,
        "destroyer" => 80.0,
        "porte_avions" => 300.0,
        _ => 0.0,
    }
}

#[derive(Default, Clone, Debug)]
pub struct Forces {
    /// Equipage requis par tout le materiel.
    pub equipage: f64,
    /// Part du materiel qui a son equipage (0 a 1).
    pub equipe: f64,
    /// Multiplicateurs de force des soldats (1 = sans materiel, 3 au plus).
    pub attaque: f64,
    pub defense: f64,
    /// Navires (portee des debarquements).
    pub navires: u32,
}

/// Force de la nation : materiel equipe rapporte au nombre de soldats.
/// Seul le materiel libre compte (celui engage a la main sur un front n'y
/// sert qu'a ce front).
pub fn forces(m: &Monde, pid: u32) -> Forces {
    let Some(p) = m.pays.get(&pid) else { return Forces::default() };
    let (soldats, _) = crate::demographie::soldats(m, pid);
    let mut f = Forces::default();
    let (mut att, mut def) = (0.0, 0.0);
    for (t, &n) in &materiel_libre(m, pid) {
        let Some(u) = unite(t) else { continue };
        if u.domaine == DOM_MISSILE || u.domaine == DOM_LANCEUR {
            continue;
        }
        f.equipage += equipage(t) * n as f64 * if p.a("mil_ecoles") { 0.7 } else { 1.0 };
        att += u.att_sol * n as f64;
        def += u.defense * n as f64;
        if u.domaine == DOM_MER {
            f.navires += n;
        }
    }
    f.equipe = if f.equipage > 0.0 { (soldats / f.equipage).min(1.0) } else { 1.0 };
    let base = soldats.max(100.0);
    // Le niveau des soldats (recrue a elite) multiplie le tout.
    let niveau = crate::entrainement::force(p);
    f.attaque = (1.0 + (att * f.equipe / base).min(2.0)) * niveau;
    f.defense = (1.0 + (def * f.equipe / base).min(2.0)) * niveau;
    f
}

// ── Verifications avant chaque action ─────────────────────────────
// Un engin ne sert qu'a une chose a la fois : avant de le vendre, de le
// faire decoller ou de l'engager, on verifie qu'il est encore possede,
// qu'il n'est pas deja utilise (engage sur un front) et que des soldats
// peuvent le porter (equipage).

/// Soldats necessaires pour servir `n` engins `t` dans le pays `p`.
pub fn equipage_pays(p: &Pays, t: &str, n: u32) -> f64 {
    equipage(t) * n as f64 * if p.a("mil_ecoles") { 0.7 } else { 1.0 }
}

/// Materiel engage a la main par `pid` sur les fronts (sauf le front `sauf`).
pub fn engage(m: &Monde, pid: u32, sauf: Option<u32>) -> BTreeMap<String, u32> {
    let mut t: BTreeMap<String, u32> = BTreeMap::new();
    for a in m.attaques.values().filter(|a| Some(a.id) != sauf) {
        let mat = if a.de == pid { a.mat_att.as_ref() } else if a.cible == Some(pid) { a.mat_def.as_ref() } else { None };
        for (k, n) in mat.into_iter().flatten() {
            *t.entry(k.clone()).or_insert(0) += n;
        }
    }
    t
}

/// Engins `t` encore possedes et pas deja engages sur un front (hors `sauf`).
pub fn libre(m: &Monde, pid: u32, t: &str, sauf: Option<u32>) -> u32 {
    let Some(p) = m.pays.get(&pid) else { return 0 };
    let possede = p.materiel.get(t).copied().unwrap_or(0);
    possede.saturating_sub(engage(m, pid, sauf).get(t).copied().unwrap_or(0))
}

/// Tout le materiel libre (possede, pas engage sur un front).
pub fn materiel_libre(m: &Monde, pid: u32) -> BTreeMap<String, u32> {
    let Some(p) = m.pays.get(&pid) else { return BTreeMap::new() };
    let eng = engage(m, pid, None);
    p.materiel
        .iter()
        .map(|(t, &n)| (t.clone(), n.saturating_sub(eng.get(t).copied().unwrap_or(0))))
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// Les soldats au repos posent leur equipement : sur chaque front, le
/// materiel engage est ramene a ce que les soldats presents peuvent porter
/// (equipage), et a ce que la nation possede encore (engins detruits,
/// vendus...). Ce qui depasse redevient libre. Vaut pour tous les niveaux
/// (recrue a elite). Sans soldat sur le front, tout est pose.
pub fn poser(m: &mut Monde) {
    let mut ids: Vec<u32> = m.attaques.keys().copied().collect();
    ids.sort();
    // Engins deja comptes, par pays, dans l'ordre des fronts.
    let mut pris: std::collections::HashMap<u32, BTreeMap<String, u32>> = Default::default();
    for id in ids {
        for camp in 0..2 {
            let a = &m.attaques[&id];
            let (pid, soldats) = if camp == 0 { (a.de, a.troupes) } else {
                match a.cible { Some(d) => (d, a.defense), None => continue }
            };
            let mat = if camp == 0 { &a.mat_att } else { &a.mat_def };
            let Some(mat) = mat.as_ref() else { continue };
            let Some(p) = m.pays.get(&pid) else { continue };
            let deja = pris.entry(pid).or_default();
            let mut garde: BTreeMap<String, u32> = BTreeMap::new();
            let mut porte = 0.0;
            // Les engins les plus lourds a servir sont poses en premier.
            let mut types: Vec<(&String, &u32)> = mat.iter().collect();
            types.sort_by(|x, y| equipage(x.0).partial_cmp(&equipage(y.0)).unwrap_or(std::cmp::Ordering::Equal));
            for (t, &n) in types {
                let possede = p.materiel.get(t).copied().unwrap_or(0).saturating_sub(deja.get(t).copied().unwrap_or(0));
                let mut k = n.min(possede);
                if soldats < 1.0 {
                    k = 0;
                }
                let par = equipage_pays(p, t, 1);
                if par > 0.0 {
                    let place = ((soldats - porte) / par).floor().max(0.0) as u32;
                    k = k.min(place);
                }
                porte += par * k as f64;
                if k > 0 {
                    garde.insert(t.clone(), k);
                    *deja.entry(t.clone()).or_insert(0) += k;
                }
            }
            if &garde != mat {
                let a = m.attaques.get_mut(&id).unwrap();
                if camp == 0 { a.mat_att = Some(garde) } else { a.mat_def = Some(garde) }
            }
        }
    }
}

/// Portee supplementaire des debarquements grace a la flotte (2 cases par
/// navire, 30 au plus).
pub fn bonus_naval(m: &Monde, pid: u32) -> i64 {
    m.portee((forces(m, pid).navires as f64 * 2.0).min(30.0))
}

/// Ajoute du materiel au stock national.
pub fn ajouter(p: &mut Pays, lot: &BTreeMap<String, u32>) {
    for (t, n) in lot {
        *p.materiel.entry(t.clone()).or_insert(0) += *n;
    }
}

/// Retire du materiel (rend false s'il n'y en a pas assez).
pub fn retirer(p: &mut Pays, t: &str, n: u32) -> bool {
    let dispo = p.materiel.get(t).copied().unwrap_or(0);
    if dispo < n {
        return false;
    }
    if dispo == n {
        p.materiel.remove(t);
    } else {
        p.materiel.insert(t.to_string(), dispo - n);
    }
    true
}

/// Case possedee la plus proche de `cible` portant le batiment `bat`.
pub fn base_proche(m: &Monde, pid: u32, bat: &str, cible: usize) -> Option<(usize, i64)> {
    (0..m.cases.len())
        .filter(|&i| m.cases[i].proprio == Some(pid) && m.cases[i].bat.as_deref() == Some(bat) && (m.cases[i].irradiee as f64) <= m.temps)
        .map(|i| (i, m.distance(i, cible)))
        .min_by_key(|&(_, d)| d)
}
