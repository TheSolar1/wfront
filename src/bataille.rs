// ══════════════════════════════════════════════════════════════════
// bataille.rs — Combats sur les fronts
//
// Une offensive contre une nation est une bataille : l'attaquant y engage
// ses soldats, le defenseur les siens (pris dans sa reserve). Les deux
// camps se font des pertes a chaque seconde selon leur force (soldats x
// materiel x produits), le terrain et les fortifications aidant celui qui
// tient ses positions. Le front avance d'une case quand l'attaquant
// domine, recule quand le defenseur contre-attaque et domine.
//
// Defense automatique, meme hors ligne : une part de la reserve (reglable,
// 50 % par defaut) part defendre les fronts, repartie selon la force des
// offensives (le front prioritaire en recoit trois fois plus). En ligne,
// chaque camp choisit ses soldats (renforts, retrait), son materiel et sa
// posture.
// ══════════════════════════════════════════════════════════════════

use crate::armee;
use crate::defs::*;
use crate::monde::*;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// Pertes par seconde et par point de force adverse.
pub const K_COMBAT: f64 = 0.004;
/// Gains gardes en memoire pour les contre-attaques.
const GAINS_MAX: usize = 3000;

/// Multiplicateur de force d'un camp : le materiel engage sur ce front, ou
/// a defaut le materiel national reparti sur tous les soldats.
pub fn multiplicateur(m: &Monde, pid: u32, soldats: f64, mat: Option<&BTreeMap<String, u32>>, attaque: bool) -> f64 {
    let Some(p) = m.pays.get(&pid) else { return 1.0 };
    let Some(mat) = mat else {
        let f = armee::forces(m, pid);
        return if attaque { f.attaque } else { f.defense };
    };
    let ecoles = if p.a("mil_ecoles") { 0.7 } else { 1.0 };
    let (mut equipage, mut force) = (0.0, 0.0);
    for (t, &n) in mat {
        let n = n.min(p.materiel.get(t).copied().unwrap_or(0)) as f64;
        let Some(u) = unite(t) else { continue };
        equipage += armee::equipage(t) * n * ecoles;
        force += if attaque { u.att_sol } else { u.defense } * n;
    }
    let equipe = if equipage > 0.0 { (soldats / equipage).min(1.0) } else { 1.0 };
    (1.0 + (force * equipe / soldats.max(100.0)).min(2.0)) * crate::entrainement::force(p)
}

/// Materiel deja engage par `pid` sur les autres fronts que `sauf`.
fn engage_ailleurs(m: &Monde, pid: u32, sauf: u32) -> BTreeMap<String, u32> {
    armee::engage(m, pid, Some(sauf))
}

/// Defense automatique : envoie (ou rappelle) les soldats de la reserve sur
/// les fronts ouverts contre chaque nation. Tourne aussi hors ligne.
pub fn repartir(m: &mut Monde, dt: f64) {
    let mut par: HashMap<u32, Vec<u32>> = HashMap::new();
    for a in m.attaques.values() {
        if let (Some(d), None) = (a.cible, a.bateau) {
            par.entry(d).or_default().push(a.id);
        }
    }
    for (d, mut ids) in par {
        ids.sort();
        let Some(p) = m.pays.get(&d) else { continue };
        let part = p.part_defense.clamp(0.0, 1.0);
        let prio = p.front_prioritaire;
        let auto: Vec<(u32, f64)> = ids
            .iter()
            .filter_map(|id| m.attaques.get(id))
            .filter(|a| a.defense_voulue.is_none())
            .map(|a| (a.id, a.troupes.max(1.0) * if Some(a.id) == prio { 3.0 } else { 1.0 }))
            .collect();
        let engages: f64 = auto.iter().filter_map(|(id, _)| m.attaques.get(id)).map(|a| a.defense).sum();
        let reserve_totale = p.troupes + engages;
        let poids_total: f64 = auto.iter().map(|x| x.1).sum::<f64>().max(1e-9);
        for id in ids {
            let Some(a) = m.attaques.get(&id) else { continue };
            let voulu = match a.defense_voulue {
                Some(v) => v.max(0.0),
                None => part * reserve_totale * auto.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or(0.0) / poids_total,
            };
            let ecart = voulu - a.defense;
            // Les renforts mettent un peu de temps a arriver.
            let debit = (40.0 + 0.25 * voulu.max(a.defense)) * dt;
            let reserve = m.pays.get(&d).map(|p| p.troupes).unwrap_or(0.0);
            let n = if ecart > 0.0 { ecart.min(debit).min(reserve) } else { -((-ecart).min(debit)) };
            if n.abs() < 1e-6 {
                continue;
            }
            m.attaques.get_mut(&id).unwrap().defense += n;
            m.pays.get_mut(&d).unwrap().troupes -= n;
        }
    }
}

/// Une seconde (dt) de bataille sur le front de l'offensive `a` contre une
/// nation. Rend false quand l'offensive est terminee.
pub fn combat(m: &mut Monde, a: &mut Attaque, dt: f64) -> bool {
    let Some(d) = a.cible else { return false };
    let Some(i) = crate::front::prochaine(m, a) else { return false };
    a.front = Some(i);
    let c = &m.cases[i];
    let t = &TERRAINS[c.terrain as usize];
    let fort = if c.bat.as_deref() == Some("fort") { 1.0 + 0.3 * c.niv as f64 } else { 1.0 };
    let terrain = (1.0 + t.defense) * fort;
    let stock_a = m.pays.get(&a.de).map(|p| 1.0 / (1.0 - crate::fabrication::effet(&p.stock, "attaque").min(0.9))).unwrap_or(1.0);
    let stock_d = m.pays.get(&d).map(|p| 1.0 + crate::fabrication::effet(&p.stock, "defense")).unwrap_or(1.0);
    // Chasseurs alpins : a l'aise en foret, collines et montagnes.
    let relief = if t.defense >= 0.25 { 0.8 } else { 0.0 };
    let alpins_a = 1.0 + relief * crate::entrainement::part(m, a.de, "alpins");
    let alpins_d = 1.0 + relief * crate::entrainement::part(m, d, "alpins");
    let fa = multiplicateur(m, a.de, a.troupes, a.mat_att.as_ref(), true) * stock_a * alpins_a;
    let fd = multiplicateur(m, d, a.defense, a.mat_def.as_ref(), false) * stock_d * alpins_d;
    let (sa, sd) = (a.troupes * fa, a.defense * fd);
    // Qui tient ses positions profite du terrain et des forts.
    let (sa_e, sd_e, kp) = match (a.posture_att, a.posture_def) {
        (0, 0) => (sa, sd * terrain, 1.0),
        (0, _) => (sa, sd, 1.3),
        (_, 0) => (sa, sd * terrain, 0.15),
        _ => (sa * 1.3, sd, 1.0),
    };
    a.forces = [sa_e, sd_e, fa, fd, terrain];

    // ── Pertes ──
    if a.defense >= 1.0 && a.troupes >= 1.0 {
        let k = K_COMBAT * kp * dt;
        let da = (k * sd_e).min(a.troupes);
        let dd = (k * sa_e).min(a.defense);
        user(m, a, 0, da);
        user(m, a, 1, dd);
        a.troupes -= da;
        a.defense -= dd;
        a.pertes_att += da;
        a.pertes_def += dd;
        // Les survivants s'aguerrissent.
        crate::entrainement::combat(m, a.de, a.troupes, dt);
        crate::entrainement::combat(m, d, a.defense, dt);
        for (pid, morts) in [(a.de, da), (d, dd)] {
            if let Some(p) = m.pays.get_mut(&pid) {
                p.pop = (p.pop - morts / 1000.0).max(0.0);
                p.deuil += morts;
            }
        }
    }
    if (m.temps / 5.0).floor() != ((m.temps - dt) / 5.0).floor() {
        a.serie.push((sa_e / (sa_e + sd_e).max(1e-9)) as f32);
        if a.serie.len() > 60 {
            a.serie.remove(0);
        }
    }

    // ── Le front bouge ──
    let e = m.echelle();
    if a.posture_att == 0 && sa_e > sd_e {
        let vitesse = (0.6 + a.troupes / 250.0).min(5.0) * e * e;
        a.progres = a.progres.max(0.0) + dt * vitesse * (1.0 - sd_e / sa_e);
        while a.progres >= 1.0 {
            a.progres -= 1.0;
            let Some(i) = crate::front::prochaine(m, a) else { return false };
            if !crate::front::prendre(m, a, i) {
                return false;
            }
            a.gains.push(i);
            if a.gains.len() > GAINS_MAX {
                a.gains.remove(0);
            }
        }
    } else if a.posture_def == 1 && sd_e > sa_e && a.defense >= 1.0 {
        let vitesse = (0.6 + a.defense / 250.0).min(5.0) * e * e;
        a.progres = a.progres.min(0.0) - dt * vitesse * (1.0 - sa_e / sd_e);
        while a.progres <= -1.0 {
            a.progres += 1.0;
            if !reprendre(m, a, d) {
                a.progres = 0.0;
                break;
            }
        }
    } else {
        a.progres = 0.0;
    }
    a.troupes >= 1.0
}

/// Contre-attaque : le defenseur reprend la derniere case gagnee par
/// l'offensive qui touche encore son territoire.
fn reprendre(m: &mut Monde, a: &mut Attaque, d: u32) -> bool {
    while let Some(k) = a.gains.pop() {
        if m.cases[k].proprio != Some(a.de) || !m.voisins(k).iter().any(|&v| m.cases[v].proprio == Some(d)) {
            continue;
        }
        let surface = 1.0 / (m.echelle() * m.echelle());
        let cout = crate::front::COUT_ENNEMI * TERRAINS[m.cases[k].terrain as usize].cout_mvt * surface * 0.5;
        if a.defense < cout {
            a.gains.push(k);
            return false;
        }
        a.defense -= cout;
        a.pertes_def += cout;
        crate::jeu::capturer(m, d, k);
        a.reprises += 1;
        a.prises = a.prises.saturating_sub(1);
        let e = m.echelle();
        crate::opinion::victoire(m, d, 1.0 / (e * e));
        return true;
    }
    false
}

/// Usure du materiel engage : `camp` 0 = attaquant, 1 = defenseur.
fn user(m: &mut Monde, a: &mut Attaque, camp: usize, morts: f64) {
    let (pid, autre, soldats) = if camp == 0 { (a.de, a.cible, a.troupes) } else { (a.cible.unwrap_or(0), Some(a.de), a.defense) };
    let mat = if camp == 0 { &mut a.mat_att } else { &mut a.mat_def };
    let Some(mat) = mat.as_mut() else { return };
    let n: u32 = mat.values().sum();
    if n == 0 || soldats <= 0.0 {
        return;
    }
    // Le materiel tombe deux fois moins vite que les soldats.
    a.usure[camp] += morts / soldats * n as f64 * 0.5;
    while a.usure[camp] >= 1.0 {
        a.usure[camp] -= 1.0;
        let Some(t) = mat.iter().filter(|(_, &n)| n > 0).max_by_key(|(_, &n)| n).map(|(t, _)| t.clone()) else { break };
        let reste = mat[&t] - 1;
        if reste == 0 {
            mat.remove(&t);
        } else {
            mat.insert(t.clone(), reste);
        }
        let puissance = unite(&t).map(|u| u.puissance).unwrap_or(0.0);
        if let Some(p) = m.pays.get_mut(&pid) {
            armee::retirer(p, &t, 1);
        }
        if let Some(p) = autre.and_then(|o| m.pays.get_mut(&o)) {
            p.stats.unites_detruites += puissance;
        }
    }
}

/// L'offensive est finie (ou rappelee) : les defenseurs rentrent, et le
/// vainqueur est annonce.
pub fn fin(m: &mut Monde, a: &Attaque) {
    let Some(d) = a.cible else { return };
    if let Some(p) = m.pays.get_mut(&d) {
        if !p.elimine {
            p.troupes += a.defense.max(0.0);
        }
        if p.front_prioritaire == Some(a.id) {
            p.front_prioritaire = None;
        }
    }
    if a.troupes < 1.0 && a.pertes_def + a.pertes_att > 0.0 {
        let (na, nd) = (m.nom_pays(a.de), m.nom_pays(d));
        let lieu = a.front.or(Some(a.vise));
        m.evenement(
            Some(d),
            "victoire",
            format!("Offensive de {} repoussée ! Pertes ennemies : {} soldats, les vôtres : {}.", na, a.pertes_att.round(), a.pertes_def.round()),
            lieu,
        );
        m.evenement(Some(a.de), "alerte", format!("Votre offensive contre {} est repoussée ({} soldats perdus).", nd, a.pertes_att.round()), lieu);
        crate::opinion::victoire(m, d, 5.0);
    }
}

fn n_de(cmd: &Value) -> f64 {
    cmd.get("n").and_then(|v| v.as_f64()).filter(|x| x.is_finite()).unwrap_or(0.0).floor()
}

/// Ordres donnes sur un front par l'un des deux camps.
pub fn ordre(m: &mut Monde, pid: u32, cmd: &Value) -> Result<String, String> {
    let id = cmd.get("id").and_then(|v| v.as_u64()).ok_or("Front manquant.")? as u32;
    let a = m.attaques.get(&id).ok_or("Ce front n'existe plus.")?;
    let attaquant = a.de == pid;
    if !attaquant && a.cible != Some(pid) {
        return Err("Ce front ne vous concerne pas.".into());
    }
    if a.cible.is_none() && !matches!(cmd.get("op").and_then(|v| v.as_str()), Some("renfort" | "retrait")) {
        return Err("Pas de bataille en terre neutre.".into());
    }
    let op = cmd.get("op").and_then(|v| v.as_str()).unwrap_or("");
    match op {
        "renfort" => {
            let reserve = m.pays.get(&pid).map(|p| p.troupes).unwrap_or(0.0);
            let n = n_de(cmd).min(reserve.floor());
            if n < 1.0 {
                return Err("Pas de soldats disponibles dans la réserve.".into());
            }
            let a = m.attaques.get_mut(&id).unwrap();
            if attaquant {
                a.troupes += n;
            } else {
                a.defense += n;
                a.defense_voulue = Some(a.defense);
            }
            m.pays.get_mut(&pid).unwrap().troupes -= n;
            Ok(format!("{} soldats envoyés en renfort.", n))
        }
        "retrait" => {
            let a = m.attaques.get_mut(&id).unwrap();
            let engages = if attaquant { a.troupes } else { a.defense };
            let n = n_de(cmd).min(engages.floor());
            if n < 1.0 {
                return Err("Aucun soldat à retirer.".into());
            }
            if attaquant {
                a.troupes -= n;
            } else {
                a.defense -= n;
                a.defense_voulue = Some(a.defense);
            }
            m.pays.get_mut(&pid).unwrap().troupes += n;
            Ok(format!("{} soldats rentrent dans la réserve.", n))
        }
        "auto" => {
            if attaquant {
                return Err("La défense automatique ne concerne que le défenseur.".into());
            }
            m.attaques.get_mut(&id).unwrap().defense_voulue = None;
            Ok("Défense automatique rétablie sur ce front.".into())
        }
        "posture" => {
            let p = cmd.get("posture").and_then(|v| v.as_str()).unwrap_or("");
            let a = m.attaques.get_mut(&id).unwrap();
            let offensive = matches!(p, "attaque" | "contre");
            if attaquant {
                a.posture_att = if offensive { 0 } else { 1 };
                Ok(if offensive { "Ordre d'attaquer : le front avance." } else { "Ordre de tenir les positions : moins de pertes, plus d'avance." }.into())
            } else {
                a.posture_def = if offensive { 1 } else { 0 };
                Ok(if offensive { "Contre-attaque : vos soldats reprennent le terrain perdu." } else { "Vos soldats tiennent leurs positions (terrain et forts en appui)." }.into())
            }
        }
        "priorite" => {
            if attaquant {
                return Err("Le front prioritaire concerne la défense.".into());
            }
            let p = m.pays.get_mut(&pid).unwrap();
            p.front_prioritaire = if p.front_prioritaire == Some(id) { None } else { Some(id) };
            Ok(if p.front_prioritaire.is_some() { "Front prioritaire : il reçoit trois fois plus de renforts automatiques." } else { "Plus de front prioritaire." }.into())
        }
        "materiel" => {
            let voulu = cmd.get("materiel").cloned().unwrap_or(Value::Null);
            if voulu.is_null() {
                let a = m.attaques.get_mut(&id).unwrap();
                if attaquant { a.mat_att = None } else { a.mat_def = None }
                return Ok("Matériel réparti automatiquement.".into());
            }
            let obj = voulu.as_object().ok_or("Matériel invalide.")?;
            let ailleurs = engage_ailleurs(m, pid, id);
            let p = m.pays.get(&pid).ok_or("Pays introuvable.")?;
            let a = &m.attaques[&id];
            let soldats = if attaquant { a.troupes } else { a.defense };
            let mut porte = 0.0;
            let mut mat = BTreeMap::new();
            for (t, v) in obj {
                let n = v.as_u64().unwrap_or(0) as u32;
                if n == 0 {
                    continue;
                }
                let u = unite(t).ok_or("Matériel inconnu.")?;
                if u.domaine != DOM_TERRE && u.domaine != DOM_AIR {
                    return Err(format!("{} ne combat pas sur le front.", u.nom));
                }
                let libre = p.materiel.get(t).copied().unwrap_or(0).saturating_sub(ailleurs.get(t).copied().unwrap_or(0));
                if n > libre {
                    return Err(format!("{} : {} disponible(s) seulement (le reste est sur d'autres fronts).", u.nom, libre));
                }
                porte += armee::equipage_pays(p, t, n);
                mat.insert(t.clone(), n);
            }
            // Les soldats du front doivent pouvoir porter (servir) ce materiel.
            if porte > soldats.floor() {
                return Err(format!("Il faut {} soldats sur ce front pour servir ce matériel (vous en avez {}).", porte.ceil(), soldats.floor()));
            }
            let total: u32 = mat.values().sum();
            let a = m.attaques.get_mut(&id).unwrap();
            if attaquant { a.mat_att = Some(mat) } else { a.mat_def = Some(mat) }
            Ok(format!("{} engins engagés sur ce front.", total))
        }
        _ => Err("Ordre inconnu.".into()),
    }
}

#[cfg(test)]
mod tests {
    use crate::defs::est_terre;
    use crate::jeu::{self, Joueur, Regles};
    use crate::monde::*;
    use serde_json::json;

    fn deux_pays_en_guerre() -> (Monde, u32, u32, Regles) {
        let mut m = Monde::generer(60, 40, 7);
        let regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let ja = Joueur { user_id: 1, nom: "A", admin: false, triche: false };
        let jb = Joueur { user_id: 2, nom: "B", admin: false, triche: false };
        jeu::commande(&mut m, &ja, &json!({"action": "rejoindre", "nom": "Alpha", "couleur": "#ef4444", "spe": "militaire"}), &regles).unwrap();
        jeu::commande(&mut m, &jb, &json!({"action": "rejoindre", "nom": "Beta", "couleur": "#3b82f6", "spe": "militaire"}), &regles).unwrap();
        let a = jeu::pays_du_joueur(&m, 1).unwrap();
        let b = jeu::pays_du_joueur(&m, 2).unwrap();
        jeu::commande(&mut m, &ja, &json!({"action": "guerre", "pays": b}), &regles).unwrap();
        (m, a, b, regles)
    }

    /// Fait se toucher les deux pays : B prend une case voisine de A.
    fn frontiere(m: &mut Monde, a: u32, b: u32) -> usize {
        let i = (0..m.cases.len())
            .find(|&i| m.cases[i].proprio.is_none() && est_terre(m.cases[i].terrain) && m.voisins(i).iter().any(|&v| m.cases[v].proprio == Some(a)))
            .unwrap();
        m.cases[i].proprio = Some(b);
        m.nb_cases.insert(b, m.cases.iter().filter(|c| c.proprio == Some(b)).count());
        i
    }

    #[test]
    fn defense_automatique_et_combat() {
        let (mut m, a, b, _) = deux_pays_en_guerre();
        let i = frontiere(&mut m, a, b);
        m.pays.get_mut(&a).unwrap().troupes = 2000.0;
        m.pays.get_mut(&b).unwrap().troupes = 1000.0;
        crate::front::etendre(&mut m, a, i, 1.0, i64::MAX).unwrap();
        let id = *m.attaques.keys().next().unwrap();
        // Quelques secondes : la moitie de la reserve de B part au front.
        for _ in 0..30 {
            super::repartir(&mut m, 1.0);
        }
        let def = m.attaques[&id].defense;
        assert!((def - 500.0).abs() < 5.0, "50 % de la reserve engagee : {}", def);
        // Le combat fait des pertes des deux cotes.
        let mut att = m.attaques.remove(&id).unwrap();
        for _ in 0..10 {
            m.temps += 1.0;
            super::combat(&mut m, &mut att, 1.0);
        }
        assert!(att.pertes_att > 0.0 && att.pertes_def > 0.0, "pertes {} / {}", att.pertes_att, att.pertes_def);
        // Fin : les defenseurs survivants rentrent dans la reserve.
        let reserve = m.pays[&b].troupes;
        super::fin(&mut m, &att);
        assert!((m.pays[&b].troupes - reserve - att.defense).abs() < 1e-6);
    }

    #[test]
    fn ordres_du_defenseur() {
        let (mut m, a, b, regles) = deux_pays_en_guerre();
        let i = frontiere(&mut m, a, b);
        m.pays.get_mut(&a).unwrap().troupes = 2000.0;
        m.pays.get_mut(&b).unwrap().troupes = 1000.0;
        crate::front::etendre(&mut m, a, i, 0.5, i64::MAX).unwrap();
        let id = *m.attaques.keys().next().unwrap();
        let jb = Joueur { user_id: 2, nom: "B", admin: false, triche: false };
        jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "renfort", "n": 300}), &regles).unwrap();
        assert_eq!(m.attaques[&id].defense, 300.0);
        assert_eq!(m.attaques[&id].defense_voulue, Some(300.0));
        jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "posture", "posture": "contre"}), &regles).unwrap();
        assert_eq!(m.attaques[&id].posture_def, 1);
        // Du materiel qu'on n'a pas : refuse.
        assert!(jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "materiel", "materiel": {"char": 5}}), &regles).is_err());
        m.pays.get_mut(&b).unwrap().materiel.insert("char".into(), 5);
        jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "materiel", "materiel": {"char": 5}}), &regles).unwrap();
        // L'attaquant ne peut pas donner d'ordres au defenseur.
        let ja = Joueur { user_id: 1, nom: "A", admin: false, triche: false };
        assert!(jeu::commande(&mut m, &ja, &json!({"action": "front", "id": id, "op": "auto"}), &regles).is_err());
    }

    #[test]
    fn chaque_engin_ne_sert_qu_une_fois() {
        let (mut m, a, b, regles) = deux_pays_en_guerre();
        let i = frontiere(&mut m, a, b);
        m.pays.get_mut(&a).unwrap().troupes = 2000.0;
        m.pays.get_mut(&b).unwrap().troupes = 1000.0;
        crate::front::etendre(&mut m, a, i, 0.5, i64::MAX).unwrap();
        let id = *m.attaques.keys().next().unwrap();
        let jb = Joueur { user_id: 2, nom: "B", admin: false, triche: false };
        jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "renfort", "n": 100}), &regles).unwrap();
        m.pays.get_mut(&b).unwrap().materiel.insert("char".into(), 10);
        // 100 soldats portent 25 chars au plus (4 par char) : 10 passent.
        jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "materiel", "materiel": {"char": 10}}), &regles).unwrap();
        assert_eq!(crate::armee::libre(&m, b, "char", None), 0);
        // Deja engages : ni vendus, ni comptes dans la force nationale.
        assert!(jeu::commande(&mut m, &jb, &json!({"action": "marche", "genre": "vendre_unite", "unite": "char", "qte": 1}), &regles).is_err());
        // Trop lourd a porter pour les soldats du front : refuse.
        m.pays.get_mut(&b).unwrap().materiel.insert("artillerie".into(), 50);
        assert!(jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "materiel", "materiel": {"char": 10, "artillerie": 50}}), &regles).is_err());
        // Les soldats rentrent au repos : ils posent leur equipement.
        jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "retrait", "n": 60}), &regles).unwrap();
        crate::armee::poser(&mut m);
        let reste = m.attaques[&id].mat_def.as_ref().unwrap().get("char").copied().unwrap_or(0);
        assert_eq!(reste, 10, "40 soldats portent encore 10 chars");
        jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "retrait", "n": 20}), &regles).unwrap();
        crate::armee::poser(&mut m);
        assert_eq!(m.attaques[&id].mat_def.as_ref().unwrap().get("char").copied().unwrap_or(0), 5);
        assert_eq!(crate::armee::libre(&m, b, "char", None), 5);
        // Les engins poses peuvent de nouveau servir (ici, etre vendus).
        jeu::commande(&mut m, &jb, &json!({"action": "marche", "genre": "vendre_unite", "unite": "char", "qte": 5}), &regles).unwrap();
        assert_eq!(m.pays[&b].materiel.get("char").copied(), Some(5));
        // Plus personne sur le front : tout est pose.
        jeu::commande(&mut m, &jb, &json!({"action": "front", "id": id, "op": "retrait", "n": 20}), &regles).unwrap();
        crate::armee::poser(&mut m);
        assert!(m.attaques[&id].mat_def.as_ref().unwrap().is_empty());
        assert_eq!(crate::armee::libre(&m, b, "char", None), 5);
    }
}
