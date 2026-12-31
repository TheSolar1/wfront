// ══════════════════════════════════════════════════════════════════
// routes.rs — Routes et voies ferrees, sans aucun ordre du joueur
//
// Chaque batiment se relie tout seul au reseau du pays par le chemin le
// plus facile (plaines plutot que montagnes), et le reseau mene a la
// capitale. Les grandes liaisons (villes, industrie, ports, batiments de
// niveau 3) deviennent des voies ferrees ou roulent des trains.
//
// Un batiment relie produit 10 % de plus, 20 % par le rail. L'ennemi coupe
// une liaison en prenant une de ses cases, ou une heure en la bombardant ;
// tout ce qui est derriere est alors isole. Le pays reconstruit seul.
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::monde::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

const PAS: f64 = 10.0;
/// Un nouveau troncon au plus toutes les 30 secondes de jeu.
const DELAI_TRONCON: f64 = 30.0;
const DUREE_COUPURE: f64 = 3600.0;
const BONUS_ROUTE: f64 = 0.10;
const BONUS_RAIL: f64 = 0.20;
/// Le rail arrive quand le pays a assez de batiments relies.
const MIN_RAIL: usize = 4;
const EXPLORATION_MAX: usize = 60_000;

/// Un troncon : du batiment jusqu'a sa jonction avec le reseau.
#[derive(Serialize, Deserialize, Clone)]
pub struct Route {
    pub cases: Vec<usize>,
    #[serde(default)]
    pub rail: bool,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Reseau {
    #[serde(default)]
    pub rev: u64,
    #[serde(default)]
    pub capitale: usize,
    #[serde(default)]
    pub routes: Vec<Route>,
    /// Cases bombardees : temps de jeu de la reparation.
    #[serde(default)]
    pub coupures: BTreeMap<usize, f64>,
    #[serde(skip)]
    prochain: f64,
    /// Batiments sans chemin possible (iles) : on reessaie plus tard.
    #[serde(skip)]
    echecs: HashMap<usize, f64>,
}

/// Resume pour l'economie et l'interface.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct EtatReseau {
    pub relies: u32,
    pub rail: u32,
    pub total: u32,
    pub coupures: u32,
    /// 0.1 = +10 % de production.
    pub bonus: f64,
}

impl Reseau {
    /// Cases reliees a la capitale, coupures comprises.
    fn atteintes(&self) -> HashSet<usize> {
        let mut ok = HashSet::from([self.capitale]);
        for r in &self.routes {
            if r.cases.last().map(|c| ok.contains(c)) != Some(true) {
                continue;
            }
            for c in r.cases.iter().rev() {
                if self.coupures.contains_key(c) {
                    break;
                }
                ok.insert(*c);
            }
        }
        ok
    }
}

/// Chemin le plus facile de `depart` jusqu'a une case du reseau, chez soi.
fn chemin(m: &Monde, pid: u32, depart: usize, but: &HashSet<usize>) -> Option<Vec<usize>> {
    let mut cout: HashMap<usize, u32> = HashMap::from([(depart, 0)]);
    let mut avant: HashMap<usize, usize> = HashMap::new();
    let mut tas = BinaryHeap::from([(Reverse(0u32), depart)]);
    while let Some((Reverse(c), i)) = tas.pop() {
        if c > cout[&i] {
            continue;
        }
        if but.contains(&i) {
            let mut v = vec![i];
            let mut k = i;
            while let Some(&p) = avant.get(&k) {
                v.push(p);
                k = p;
            }
            v.reverse();
            return Some(v);
        }
        if cout.len() > EXPLORATION_MAX {
            return None;
        }
        for v in m.voisins(i) {
            let k = &m.cases[v];
            if k.proprio != Some(pid) || !est_terre(k.terrain) {
                continue;
            }
            // Un sol jamais tout a fait egal : la route serpente au lieu de
            // suivre les axes de la grille.
            let grain = (v as u32).wrapping_mul(2654435761) >> 28;
            let pas = (TERRAINS[k.terrain as usize].cout_mvt.max(0.5) * 16.0) as u32 + grain;
            let n = c + pas;
            if cout.get(&v).map(|&x| n < x).unwrap_or(true) {
                cout.insert(v, n);
                avant.insert(v, i);
                tas.push((Reverse(n), v));
            }
        }
    }
    None
}

pub fn evoluer(m: &mut Monde, dt: f64) {
    if (m.temps / PAS).floor() == ((m.temps - dt) / PAS).floor() {
        return;
    }
    let mut bats: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, c) in m.cases.iter().enumerate() {
        if let (Some(p), true) = (c.proprio, c.bat.is_some()) {
            bats.entry(p).or_default().push(i);
        }
    }
    let ids: Vec<u32> = m.pays.values().filter(|p| !p.elimine).map(|p| p.id).collect();
    let morts: Vec<u32> = m.routes.iter().filter(|(k, r)| !ids.contains(k) && !r.routes.is_empty()).map(|(k, _)| *k).collect();
    for k in morts {
        m.routes_rev += 1;
        let rev = m.routes_rev;
        m.routes.insert(k, Reseau { rev, ..Default::default() });
    }
    for pid in ids {
        let mut r = m.routes.remove(&pid).unwrap_or_default();
        if avancer(m, pid, &mut r, bats.get(&pid).map(|v| v.as_slice()).unwrap_or(&[])) {
            m.routes_rev += 1;
            r.rev = m.routes_rev;
        }
        m.routes.insert(pid, r);
    }
}

/// Un pas du reseau d'un pays. Rend true s'il a change.
fn avancer(m: &mut Monde, pid: u32, r: &mut Reseau, bats: &[usize]) -> bool {
    let capitale = m.pays[&pid].capitale;
    let mut change = false;
    if r.capitale != capitale {
        *r = Reseau { capitale, ..Default::default() };
        change = true;
    }
    // Troncons perdus : une case a change de main, ou la suite n'existe plus.
    let avant = r.routes.len();
    let mut la: HashSet<usize> = HashSet::from([capitale]);
    r.routes.retain(|t| {
        let ok = t.cases.iter().all(|&c| m.cases[c].proprio == Some(pid)) && t.cases.last().map(|c| la.contains(c)).unwrap_or(false);
        if ok {
            la.extend(t.cases.iter().copied());
        }
        ok
    });
    // Un cul-de-sac sans batiment ne sert plus a rien.
    let jonctions: HashSet<usize> = r.routes.iter().filter_map(|t| t.cases.last().copied()).collect();
    let conquis = avant - r.routes.len();
    r.routes.retain(|t| m.cases[t.cases[0]].bat.is_some() || t.cases[..t.cases.len() - 1].iter().any(|c| jonctions.contains(c)));
    change |= r.routes.len() != avant;
    let temps = m.temps;
    let n = r.coupures.len();
    r.coupures.retain(|c, t| *t > temps && la.contains(c));
    change |= r.coupures.len() != n;

    // Le pays construit : un batiment isole d'abord, puis le rail.
    if temps >= r.prochain {
        r.echecs.retain(|_, t| *t > temps);
        let isole = bats.iter().copied().filter(|b| !la.contains(b) && !r.echecs.contains_key(b)).min_by_key(|&b| (m.distance(b, capitale), b));
        if let Some(b) = isole {
            match chemin(m, pid, b, &la) {
                Some(cases) => {
                    r.routes.push(Route { cases, rail: false });
                    r.prochain = temps + DELAI_TRONCON;
                    change = true;
                }
                None => {
                    r.echecs.insert(b, temps + 1800.0);
                }
            }
        } else if r.routes.len() >= MIN_RAIL {
            let grand = |i: usize| {
                let c = &m.cases[i];
                c.niv >= 3 || matches!(c.bat.as_deref(), Some("ville" | "usine" | "port" | "usine_blindes" | "raffinerie" | "centre_commercial"))
            };
            if let Some(k) = r.routes.iter().position(|t| !t.rail && t.cases.len() > 2 && grand(t.cases[0])) {
                // Le train va jusqu'a la capitale : les troncons suivants aussi.
                let mut k = Some(k);
                while let Some(x) = k {
                    r.routes[x].rail = true;
                    let fin = *r.routes[x].cases.last().unwrap();
                    k = r.routes[..x].iter().position(|t| t.cases.contains(&fin)).filter(|&y| !r.routes[y].rail);
                }
                r.prochain = temps + DELAI_TRONCON;
                change = true;
            }
        }
    }

    let ok = r.atteintes();
    let mut e = EtatReseau { coupures: r.coupures.len() as u32, ..Default::default() };
    let rails: HashSet<usize> = r.routes.iter().filter(|t| t.rail).flat_map(|t| t.cases.iter().copied()).collect();
    let (mut poids, mut somme) = (0.0, 0.0);
    for &b in bats.iter().filter(|&&b| b != capitale) {
        let n = m.cases[b].niv.max(1) as f64;
        e.total += 1;
        poids += n;
        if ok.contains(&b) {
            e.relies += 1;
            let rail = rails.contains(&b);
            e.rail += rail as u32;
            somme += n * if rail { BONUS_RAIL } else { BONUS_ROUTE };
        }
    }
    e.bonus = if poids > 0.0 { (somme / poids * 1000.0).round() / 1000.0 } else { 0.0 };
    let isoles = m.pays[&pid].reseau.relies.saturating_sub(e.relies);
    m.pays.get_mut(&pid).unwrap().reseau = e;
    if conquis > 0 && isoles > 0 {
        m.evenement(Some(pid), "alerte", format!("L'ennemi coupe vos routes : {} bâtiment(s) isolé(s) produisent moins.", isoles), None);
    }
    change
}

/// Une frappe (missile, raid) coupe les routes de la zone pendant une heure.
pub fn frapper(m: &mut Monde, zone: &[usize]) {
    let fin = m.temps + DUREE_COUPURE;
    let mut touches = Vec::new();
    for (&pid, r) in m.routes.iter_mut() {
        let cases: HashSet<usize> = r.routes.iter().flat_map(|t| t.cases.iter().copied()).collect();
        let n = r.coupures.len();
        for c in zone.iter().filter(|c| cases.contains(c)) {
            r.coupures.insert(*c, fin);
        }
        if r.coupures.len() > n {
            touches.push(pid);
        }
    }
    for pid in touches {
        m.routes_rev += 1;
        let rev = m.routes_rev;
        m.routes.get_mut(&pid).unwrap().rev = rev;
        m.evenement(Some(pid), "alerte", "Une frappe a coupé une de vos routes : réparation dans une heure.".into(), zone.first().copied());
    }
}

/// Reseaux modifies depuis `rev`, sous forme compacte : case de depart et
/// direction (0 a 5) de chaque pas.
pub fn vue(m: &Monde, rev: u64) -> Vec<Value> {
    m.routes
        .iter()
        .filter(|(_, r)| r.rev > rev)
        .map(|(pid, r)| {
            let t: Vec<Value> = r
                .routes
                .iter()
                .map(|t| {
                    let pas: String = t.cases.windows(2).map(|w| direction(m, w[0], w[1])).collect();
                    json!([t.rail as u8, t.cases[0], pas])
                })
                .collect();
            json!({ "pays": pid, "t": t, "c": r.coupures.keys().collect::<Vec<_>>() })
        })
        .collect()
}

/// Direction du voisin `b` de `a`, dans l'ordre de Grille.voisins (client).
fn direction(m: &Monde, a: usize, b: usize) -> char {
    let l = m.largeur as i64;
    let (dx, dy) = (b as i64 % l - a as i64 % l, b as i64 / l - a as i64 / l);
    let d: [(i64, i64); 6] = if (a as i64 / l) & 1 == 0 {
        [(1, 0), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1)]
    } else {
        [(1, 0), (1, -1), (0, -1), (-1, 0), (0, 1), (1, 1)]
    };
    char::from(b'0' + d.iter().position(|&x| x == (dx, dy)).unwrap_or(0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, BASE_ID};
    use crate::jeu::{self, Regles};

    fn monde() -> (Monde, u32, Vec<usize>) {
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 1, &Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 });
        let a = jeu::pays_du_joueur(&m, BASE_ID).unwrap();
        let cap = m.pays[&a].capitale;
        for i in m.rayon(cap, 6) {
            m.cases[i].proprio = Some(a);
            m.cases[i].terrain = T_PLAINE;
        }
        let loin: Vec<usize> = m.rayon(cap, 6).into_iter().filter(|&i| m.distance(i, cap) == 5).step_by(5).take(5).collect();
        for &i in &loin {
            m.cases[i].bat = Some("ville".into());
            m.cases[i].niv = 1;
        }
        (m, a, loin)
    }

    fn passer(m: &mut Monde, n: usize) {
        for _ in 0..n {
            m.temps += 30.0;
            evoluer(m, 30.0);
        }
    }

    #[test]
    fn le_reseau_pousse_seul_puis_devient_rail() {
        let (mut m, a, villes) = monde();
        assert_eq!(m.pays[&a].reseau.bonus, 0.0);
        passer(&mut m, 40);
        let e = m.pays[&a].reseau.clone();
        assert_eq!(e.relies, e.total);
        assert!(e.total >= villes.len() as u32 && e.rail >= villes.len() as u32, "{} {}", e.total, e.rail);
        assert!(e.bonus > BONUS_ROUTE);
        // Vue compacte : les directions ramenent bien a la jonction.
        let v = vue(&m, 0);
        let t = &v[0]["t"][0];
        let (mut i, fin) = (t[1].as_u64().unwrap() as usize, *m.routes[&a].routes[0].cases.last().unwrap());
        for c in t[2].as_str().unwrap().bytes() {
            let (x, y) = ((i % m.largeur) as i64, (i / m.largeur) as i64);
            let d = if y & 1 == 0 { [(1, 0), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1)] } else { [(1, 0), (1, -1), (0, -1), (-1, 0), (0, 1), (1, 1)] }[(c - b'0') as usize];
            i = ((y + d.1) * m.largeur as i64 + x + d.0) as usize;
        }
        assert_eq!(i, fin);
        assert!(vue(&m, m.routes_rev).is_empty());
    }

    #[test]
    fn bombardement_et_conquete_coupent() {
        let (mut m, a, _) = monde();
        passer(&mut m, 40);
        let avant = m.pays[&a].reseau.clone();
        let r = &m.routes[&a].routes[0];
        let c = r.cases[r.cases.len() - 2];
        frapper(&mut m, &[c]);
        passer(&mut m, 1);
        assert!(m.pays[&a].reseau.relies < avant.relies, "coupee");
        passer(&mut m, 125);
        assert_eq!(m.pays[&a].reseau.relies, avant.relies, "reparee au bout d'une heure");
        m.cases[c].proprio = None;
        m.temps += 10.0;
        evoluer(&mut m, 10.0);
        assert!(m.routes[&a].routes.iter().all(|r| !r.cases.contains(&c)));
        passer(&mut m, 40);
        assert_eq!(m.pays[&a].reseau.relies, m.pays[&a].reseau.total, "le pays contourne");
    }
}
