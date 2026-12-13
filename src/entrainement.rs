// ══════════════════════════════════════════════════════════════════
// entrainement.rs — Niveau des soldats et unites specialisees
//
// Niveau (experience, 0 a 3) : recrue, regulier, veteran, elite. Il
// multiplie la force des soldats (x0,85 a x1,45). Il monte avec un
// programme d'entrainement paye en credits (plafonne selon les casernes :
// l'elite ne s'obtient qu'au combat) et avec l'experience des batailles ;
// les nouvelles recrues le font baisser.
//
// Qualifications : une partie des soldats est formee comme parachutistes
// (largage derriere les lignes depuis une base aerienne), fusiliers marins
// (debarquements plus forts) ou chasseurs alpins (forets, collines,
// montagnes).
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::jeu::Bilan;
use crate::monde::*;
use serde::Serialize;
use std::collections::HashMap;

pub const NIVEAUX: [&str; 4] = ["Recrue", "Régulier", "Vétéran", "Élite"];

#[derive(Serialize)]
pub struct QualifDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub desc: &'static str,
    /// Credits par soldat forme.
    pub cout: f64,
    pub tech: &'static str,
}

pub const QUALIFS: &[QualifDef] = &[
    QualifDef { id: "paras", nom: "Parachutistes", icone: "parachute-box",
        desc: "Sautent derrière les lignes ennemies ou sur des terres lointaines, jusqu'à 15 cases d'une base aérienne (clic sur la case › Parachutage). Après le saut, les survivants rejoignent les troupes ordinaires.", cout: 3.0, tech: "mil_aviation" },
    QualifDef { id: "marines", nom: "Fusiliers marins", icone: "anchor", desc: "Spécialistes du débarquement : vos débarquements frappent jusqu'à deux fois plus fort.", cout: 3.0, tech: "mil_marine" },
    QualifDef { id: "alpins", nom: "Chasseurs alpins", icone: "mountain", desc: "À l'aise en forêt, dans les collines et en montagne : jusqu'à +80 % de force sur ces terrains, en attaque comme en défense.", cout: 2.0, tech: "" },
];

/// Programmes d'entrainement : credits par minute pour 1000 soldats, et
/// gain de niveau par heure.
pub const PROGRAMMES: [(&str, f64, f64); 3] = [("Aucun", 0.0, 0.0), ("Léger", 2.0, 0.15), ("Intensif", 6.0, 0.4)];
/// Duree de formation d'une qualification (s de jeu).
pub const FORMATION_QUALIF: f64 = 1200.0;
/// Portee d'un largage de parachutistes depuis une base aerienne (cases de reference).
pub const PORTEE_PARA: f64 = 15.0;

pub fn nom_niveau(xp: f64) -> &'static str {
    NIVEAUX[((xp + 0.25) as usize).min(3)]
}

/// Multiplicateur de force du niveau des soldats.
pub fn force(p: &Pays) -> f64 {
    0.85 + 0.2 * p.experience.clamp(0.0, 3.0)
}

/// Niveau maximal par l'entrainement seul (casernes, ecoles d'equipage).
pub fn plafond(p: &Pays, b: &Bilan) -> f64 {
    (1.5 + 0.1 * b.n("caserne") + if p.a("mil_ecoles") { 0.2 } else { 0.0 }).min(2.4)
}

/// Des recrues rejoignent l'armee : elles arrivent avec un niveau faible.
pub fn recrues(p: &mut Pays, deja: f64, n: f64) {
    if n <= 0.0 {
        return;
    }
    let niveau = if p.a("mil_ecoles") { 0.35 } else { 0.2 };
    p.experience = (p.experience * deja.max(0.0) + niveau * n) / (deja.max(0.0) + n);
}

/// Part des soldats qualifies `id` (0 a 1).
pub fn part(m: &Monde, pid: u32, id: &str) -> f64 {
    let Some(p) = m.pays.get(&pid) else { return 0.0 };
    let q = p.qualifs.get(id).copied().unwrap_or(0.0);
    if q <= 0.0 {
        return 0.0;
    }
    let (sold, _) = crate::demographie::soldats(m, pid);
    (q / sold.max(1.0)).min(1.0)
}

/// Experience gagnee au combat : `engages` soldats se sont battus `dt` s.
pub fn combat(m: &mut Monde, pid: u32, engages: f64, dt: f64) {
    let (sold, _) = crate::demographie::soldats(m, pid);
    let Some(p) = m.pays.get_mut(&pid) else { return };
    let avant = nom_niveau(p.experience);
    let k = (engages / sold.max(1.0)).min(1.0);
    p.experience = (p.experience + dt * 0.0003 * k).min(3.0);
    let apres = nom_niveau(p.experience);
    if apres != avant && p.experience > 1.5 {
        m.evenement(Some(pid), "info", format!("Aguerris par les combats, vos soldats atteignent le niveau {}.", apres.to_lowercase()), None);
    }
}

/// Programme d'entrainement, qualifications terminees, et qualifies perdus.
pub fn evoluer(m: &mut Monde, bl: &HashMap<u32, Bilan>, dt: f64) {
    let temps = m.temps;
    let ids: Vec<u32> = m.pays.values().filter(|p| !p.elimine).map(|p| p.id).collect();
    for pid in ids {
        let (sold, _) = crate::demographie::soldats(m, pid);
        let Some(b) = bl.get(&pid) else { continue };
        let p = m.pays.get_mut(&pid).unwrap();
        // Programme d'entrainement.
        let k = (p.entrainement as usize).min(PROGRAMMES.len() - 1);
        if k > 0 {
            let cout = PROGRAMMES[k].1 * sold / 1000.0 * dt / 60.0;
            let max = plafond(p, b);
            if p.res[CR] < cout {
                p.entrainement = 0;
                m.evenement(Some(pid), "alerte", "Entraînement arrêté : caisses vides.".into(), None);
                continue;
            }
            if p.experience < max {
                p.res[CR] -= cout;
                // Plus lent a l'approche du plafond.
                let gain = PROGRAMMES[k].2 / 3600.0 * dt * (1.0 - p.experience / max).max(0.1);
                p.experience = (p.experience + gain).min(max);
            }
        }
        // Formations de qualification terminees.
        let mut finies: Vec<(String, f64)> = Vec::new();
        p.qualif_formation.retain(|l| {
            if l.2 <= temps {
                finies.push((l.0.clone(), l.1));
                false
            } else {
                true
            }
        });
        for (q, n) in finies {
            *p.qualifs.entry(q).or_insert(0.0) += n;
        }
        // Les qualifies tombent avec les autres : jamais plus que les soldats.
        let total: f64 = p.qualifs.values().sum();
        if total > sold && total > 0.0 {
            let f = sold / total;
            for v in p.qualifs.values_mut() {
                *v *= f;
            }
        }
        p.qualifs.retain(|_, v| *v >= 1.0);
    }
}

/// Former `n` soldats de la reserve a une qualification.
pub fn former(m: &mut Monde, pid: u32, id: &str, n: f64) -> Result<String, String> {
    let q = QUALIFS.iter().find(|q| q.id == id).ok_or("Qualification inconnue.")?;
    let (sold, _) = crate::demographie::soldats(m, pid);
    let temps = m.temps;
    let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
    if !q.tech.is_empty() && !p.a(q.tech) {
        return Err(format!("{} : technologie « {} » requise.", q.nom, tech(q.tech).map(|t| t.nom).unwrap_or(q.tech)));
    }
    let n = if n.is_finite() { n.floor() } else { 0.0 };
    if n < 10.0 {
        return Err("Formez au moins 10 soldats.".into());
    }
    let deja: f64 = p.qualifs.values().sum::<f64>() + p.qualif_formation.iter().map(|l| l.1).sum::<f64>();
    if deja + n > sold.floor() {
        return Err(format!("Pas assez de soldats non qualifiés : {} disponibles.", (sold - deja).max(0.0).floor()));
    }
    let cout = (q.cout * n).ceil();
    if p.res[CR] < cout {
        return Err(format!("Il faut {} crédits.", cout));
    }
    p.res[CR] -= cout;
    p.qualif_formation.push((q.id.to_string(), n, temps + FORMATION_QUALIF));
    Ok(format!("{} soldats partent se former : {} ({} min).", n, q.nom.to_lowercase(), (FORMATION_QUALIF / 60.0).round()))
}

/// Largage de `n` parachutistes sur la case `i` (terre neutre ou ennemie).
pub fn parachuter(m: &mut Monde, pid: u32, i: usize, n: f64, maint: i64) -> Result<String, String> {
    let c = m.cases.get(i).ok_or("Case invalide.")?;
    if !est_terre(c.terrain) || m.zone_morte(i) {
        return Err("Visez une case de terre.".into());
    }
    let cible = c.proprio;
    if cible == Some(pid) {
        return Err("Cette province est déjà à vous.".into());
    }
    if let Some(d) = cible {
        if !m.en_guerre(pid, d) {
            return Err(format!("Vous n'êtes pas en guerre contre {}.", m.nom_pays(d)));
        }
        if m.pays.get(&d).map(|p| p.protection > maint).unwrap_or(false) {
            return Err("Cette nation est encore sous protection.".into());
        }
    }
    let portee = m.portee(PORTEE_PARA);
    let (_, d) = crate::armee::base_proche(m, pid, "aeroport", i).filter(|&(_, d)| d <= portee).ok_or(format!("Il faut une base aérienne à moins de {} cases.", portee))?;
    let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
    let paras = p.qualifs.get("paras").copied().unwrap_or(0.0);
    let n = if n.is_finite() { n.floor() } else { 0.0 }.min(paras.floor()).min(p.troupes.floor());
    if n < 10.0 {
        return Err("Pas assez de parachutistes prêts dans la réserve (au moins 10).".into());
    }
    p.troupes -= n;
    *p.qualifs.get_mut("paras").unwrap() -= n;
    let id = m.nouvel_id();
    // Comme un debarquement : le vol, puis la prise de la zone de saut.
    let vol = 3.0 + d as f64 * 0.5;
    m.attaques.insert(id, Attaque::nouvelle(id, pid, cible, n, i, Some((i, vol))));
    if let Some(d) = cible {
        let nom = m.nom_pays(pid);
        m.attaque(d, format!("Des parachutistes de {} sautent sur votre territoire !", nom), Some(i));
    }
    Ok(format!("{} parachutistes décollent : saut dans {} s.", n, vol.round()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn niveaux_et_recrues() {
        assert_eq!(nom_niveau(0.0), "Recrue");
        assert_eq!(nom_niveau(1.0), "Régulier");
        assert_eq!(nom_niveau(2.0), "Vétéran");
        assert_eq!(nom_niveau(2.9), "Élite");
        let regles = crate::jeu::Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(40, 30, 3);
        crate::essais::fonder(&mut m, 1, &regles);
        let pid = *m.pays.keys().next().unwrap();
        let p = m.pays.get_mut(&pid).unwrap();
        p.experience = 2.0;
        recrues(p, 1000.0, 1000.0);
        assert!((p.experience - 1.1).abs() < 1e-9, "moitie de recrues : {}", p.experience);
    }

    #[test]
    fn formation_et_parachutage() {
        let regles = crate::jeu::Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(60, 40, 5);
        crate::essais::fonder(&mut m, 1, &regles);
        let pid = *m.pays.keys().next().unwrap();
        {
            let p = m.pays.get_mut(&pid).unwrap();
            p.troupes = 2000.0;
            p.res[CR] = 1e6;
        }
        // Technologie requise pour les parachutistes.
        assert!(former(&mut m, pid, "paras", 100.0).is_err());
        m.pays.get_mut(&pid).unwrap().techs.push("mil_aviation".into());
        former(&mut m, pid, "paras", 500.0).unwrap();
        m.temps += FORMATION_QUALIF + 1.0;
        let bl: HashMap<u32, Bilan> = m.pays.keys().map(|&k| (k, Bilan::default())).collect();
        evoluer(&mut m, &bl, 1.0);
        assert_eq!(m.pays[&pid].qualifs.get("paras").copied(), Some(500.0));
        // Sans base aerienne : refuse. Avec une base : largage sur terre neutre.
        let a_moi: Vec<usize> = (0..m.cases.len()).filter(|&i| m.cases[i].proprio == Some(pid)).collect();
        let cible = (0..m.cases.len())
            .find(|&i| m.cases[i].proprio.is_none() && est_terre(m.cases[i].terrain) && !m.zone_morte(i) && a_moi.iter().any(|&k| m.distance(k, i) <= 5) && a_moi.iter().all(|&k| m.distance(k, i) >= 3))
            .expect("case neutre proche");
        assert!(parachuter(&mut m, pid, cible, 200.0, i64::MAX).is_err());
        let base = *a_moi.iter().min_by_key(|&&k| m.distance(k, cible)).unwrap();
        m.cases[base].bat = Some("aeroport".into());
        parachuter(&mut m, pid, cible, 200.0, i64::MAX).unwrap();
        let p = &m.pays[&pid];
        assert_eq!(p.troupes, 1800.0);
        assert_eq!(p.qualifs.get("paras").copied(), Some(300.0));
        assert!(m.attaques.values().any(|a| a.de == pid && a.bateau.map(|b| b.0) == Some(cible)));
    }
}
