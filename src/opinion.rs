// ══════════════════════════════════════════════════════════════════
// Opinion publique et regimes politiques
// ══════════════════════════════════════════════════════════════════
//
// Chaque nation a le regime de son vrai pays (on ne peut pas en changer) :
// democratie, dictature ou regime communiste, d'apres l'indice de
// democratie de l'EIU (les monarchies sont classees selon le pouvoir reel
// du monarque : absolu = dictature, parlementaire = democratie).
//
// L'opinion (0 a 100) suit doucement une cible : elle baisse avec une TVA
// elevee, le chomage, les guerres et leurs morts, les habitants d'une
// autre religion ; elle monte avec les hopitaux et services, les victoires
// et une TVA basse. La « soumission » de la population attenue les
// mecontentements : sous une dictature, les gens se plaignent peu.
//
// Sous 40 : greves (moins de travailleurs), plus de revoltes, moins de
// recrues. Sous 25 : des revoltes populaires, meme sans differend religieux.

use crate::jeu::Bilan;
use crate::monde::*;
use std::collections::HashMap;

pub const DEMOCRATIE: u8 = 0;
pub const DICTATURE: u8 = 1;
pub const COMMUNISTE: u8 = 2;

pub const NOMS_REGIMES: [&str; 3] = ["Démocratie", "Dictature", "Régime communiste"];

/// Sous ce seuil, la population fait greve.
pub const SEUIL_GREVE: f64 = 40.0;
/// Sous ce seuil, des revoltes populaires eclatent.
pub const SEUIL_REVOLTE: f64 = 25.0;

const COMMUNISTES: &[&str] = &["CN", "CU", "VN", "LA", "KP"];

/// Regimes autoritaires (indice EIU), monarchies absolues et juntes.
const DICTATURES: &[&str] = &[
    "AE", "AF", "AO", "AZ", "BF", "BH", "BI", "BN", "BY", "CD", "CF", "CG", "CM", "DJ", "DZ", "EG", "ER", "ET", "GA", "GN", "GQ", "GW", "HT", "IQ",
    "IR", "JO", "KG", "KH", "KM", "KW", "KZ", "LB", "LY", "ML", "MM", "MZ", "NE", "NI", "OM", "PK", "PS", "QA", "RU", "RW", "SA", "SD", "SO", "SS",
    "SY", "SZ", "TD", "TG", "TJ", "TM", "UZ", "VA", "VE", "YE", "ZW",
];

/// Populations plus ou moins dociles que ne le voudrait leur regime.
const SOUMISSIONS: &[(&str, f64)] = &[
    ("KP", 0.95), ("VA", 0.95), ("TM", 0.9), ("ER", 0.9), ("AE", 0.85), ("QA", 0.85), ("BN", 0.85), ("SA", 0.8), ("CN", 0.8),
    ("RU", 0.75), ("BY", 0.65), ("CU", 0.6), ("SG", 0.55), ("NI", 0.55), ("JP", 0.5), ("IR", 0.45), ("VE", 0.45), ("IQ", 0.45),
    ("LY", 0.45), ("SY", 0.45), ("CH", 0.45), ("MM", 0.4), ("NO", 0.4), ("SE", 0.4), ("DK", 0.4), ("FI", 0.4), ("KR", 0.35),
    ("DE", 0.35), ("LB", 0.35), ("GB", 0.3), ("HT", 0.3), ("US", 0.2), ("IT", 0.2), ("CL", 0.2), ("GR", 0.15), ("AR", 0.15),
    ("FR", 0.1),
];

/// Regime et soumission d'un vrai pays (code ISO).
pub fn regime_reel(code: &str) -> (u8, f64) {
    let regime = if COMMUNISTES.contains(&code) {
        COMMUNISTE
    } else if DICTATURES.contains(&code) {
        DICTATURE
    } else {
        DEMOCRATIE
    };
    let defaut = match regime {
        DEMOCRATIE => 0.25,
        DICTATURE => 0.7,
        _ => 0.75,
    };
    let s = SOUMISSIONS.iter().find(|(c, _)| *c == code).map(|x| x.1).unwrap_or(defaut);
    (regime, s)
}

/// Code du vrai pays dirige (carte du monde), sinon None.
fn code_reel(m: &Monde, p: &Pays) -> Option<&'static str> {
    if !m.monde_reel || m.regions.is_empty() {
        return None;
    }
    let cap = p.capitale.min(m.cases.len().saturating_sub(1));
    let k = if p.pays_reel > 0 { p.pays_reel } else { m.region(cap) };
    pays_reels().get((k as usize).wrapping_sub(1)).map(|pr| pr.code.as_str())
}

/// Part des greves (0 = aucune, 1 = greve generale) selon l'opinion.
pub fn greve(opinion: f64) -> f64 {
    ((SEUIL_GREVE - opinion) / SEUIL_GREVE).clamp(0.0, 1.0)
}

/// Une victoire (points : 1 = une case de la carte de reference).
pub fn victoire(m: &mut Monde, pid: u32, points: f64) {
    if let Some(p) = m.pays.get_mut(&pid) {
        p.gloire += points.max(0.0);
    }
}

/// Cible de l'opinion et son detail.
pub fn cible(p: &Pays, b: &Bilan, guerres: usize) -> (f64, Vec<(String, f64)>) {
    // Une population docile se plaint moins (democratie ordinaire : x1).
    let k = (1.0 - p.soumission.clamp(0.0, 1.0)) / 0.75;
    let mut f: Vec<(String, f64)> = Vec::new();
    let mut ajoute = |nom: &str, v: f64| {
        if v.abs() >= 0.05 {
            f.push((nom.to_string(), (v * 10.0).round() / 10.0));
        }
    };
    let tva = p.tva.clamp(0.0, 1.0);
    // 20 % (le taux de depart) ne fache personne.
    if tva > 0.2 {
        ajoute("TVA élevée", -(tva - 0.2) * 80.0 * k);
    } else {
        ajoute("TVA basse", (0.2 - tva) * 75.0);
    }
    ajoute("Chômage", -((b.chomage - 0.05).max(0.0) * 60.0).min(25.0) * k);
    ajoute("Guerres en cours", -(4.0 * guerres as f64).min(12.0) * k);
    let pop = (p.pop * 1000.0).max(1.0);
    ajoute("Morts à la guerre", -(p.deuil / pop * 1500.0).min(25.0) * k);
    let total: f64 = b.religions.iter().map(|x| x.1).sum();
    let autres: f64 = b.religions.iter().filter(|x| x.0 != p.religion).map(|x| x.1).sum();
    if total > 0.0 && p.religion > 0 {
        ajoute("Autres religions", -(autres / total) * 25.0 * k);
    }
    let services = b.n("hopital") + 0.5 * b.n("centre_commercial") + 0.3 * b.n("commissariat");
    let mut svc = (services / (p.pop / 100.0).max(1.0) * 5.0).min(15.0);
    if p.a("eco_etat_providence") {
        svc += 5.0;
    }
    ajoute("Hôpitaux et services", svc);
    ajoute("Victoires", (p.gloire * 0.5).min(15.0));
    // Politiques, decisions, grands projets, lassitude (strategie.rs).
    let mut causes: std::collections::BTreeMap<&str, f64> = Default::default();
    for (nom, v) in &b.mods.opinion {
        *causes.entry(nom).or_insert(0.0) += if *v < 0.0 { v * k } else { *v };
    }
    for (nom, v) in causes {
        ajoute(nom, v);
    }
    let total = 60.0 + f.iter().map(|x| x.1).sum::<f64>();
    (total.clamp(0.0, 100.0), f)
}

/// Toutes les 10 secondes de jeu : regimes, cible, opinion, greves.
pub fn evoluer(m: &mut Monde, bl: &HashMap<u32, Bilan>, dt: f64) {
    if (m.temps / 10.0).floor() == ((m.temps - dt) / 10.0).floor() {
        return;
    }
    let pas = 10.0;
    // Deuils et victoires s'effacent (moitie en 2 jours).
    let oubli = 0.5f64.powf(pas / 172_800.0);
    let ids: Vec<u32> = m.pays.values().filter(|p| !p.elimine).map(|p| p.id).collect();
    for pid in ids {
        let regime = m.pays.get(&pid).and_then(|p| code_reel(m, p)).map(regime_reel).unwrap_or((DEMOCRATIE, 0.25));
        let guerres = m.pays.keys().filter(|&&o| m.en_guerre(pid, o)).count();
        let Some(b) = bl.get(&pid) else { continue };
        let p = m.pays.get_mut(&pid).unwrap();
        p.regime = regime.0;
        p.soumission = regime.1;
        p.deuil *= oubli;
        p.gloire *= oubli;
        let (c, f) = cible(p, b, guerres);
        // Une demi-heure pour s'en rapprocher.
        p.opinion += (c - p.opinion) * (pas / 1800.0).min(1.0);
        p.opinion = p.opinion.clamp(0.0, 100.0);
        p.opinion_facteurs = f;
        let greve_avant = p.greve;
        p.greve = p.opinion < SEUIL_GREVE + if greve_avant { 3.0 } else { 0.0 };
        if p.greve && !greve_avant {
            m.evenement(
                Some(pid),
                "alerte",
                "Grèves : la population est mécontente (opinion sous 40). Moins de travailleurs, moins de recrues et plus de révoltes. Baissez la TVA, construisez des hôpitaux ou gagnez des batailles.".into(),
                None,
            );
        } else if !p.greve && greve_avant {
            m.evenement(Some(pid), "info", "Fin des grèves : l'opinion remonte.".into(), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regimes_reels() {
        assert_eq!(regime_reel("FR").0, DEMOCRATIE);
        assert_eq!(regime_reel("GB").0, DEMOCRATIE, "monarchie parlementaire");
        assert_eq!(regime_reel("SA").0, DICTATURE, "monarchie absolue");
        assert_eq!(regime_reel("CN").0, COMMUNISTE);
        assert!(regime_reel("KP").1 > regime_reel("FR").1);
    }

    #[test]
    fn dictature_moins_mecontente() {
        let b = Bilan { chomage: 0.3, ..Default::default() };
        let mut m = Monde::generer(40, 30, 3);
        let regles = crate::jeu::Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let j = crate::jeu::Joueur { user_id: 1, nom: "A", admin: false, triche: false };
        crate::jeu::commande(&mut m, &j, &serde_json::json!({"action": "rejoindre", "nom": "Alpha", "couleur": "#ef4444", "spe": "militaire"}), &regles).unwrap();
        let mut p = m.pays.values().next().unwrap().clone();
        p.tva = 0.5;
        p.soumission = 0.25;
        let (democratie, _) = cible(&p, &b, 2);
        p.soumission = 0.8;
        let (dictature, _) = cible(&p, &b, 2);
        assert!(democratie < SEUIL_GREVE, "democratie en colere : {}", democratie);
        assert!(dictature > democratie + 20.0, "dictature docile : {} contre {}", dictature, democratie);
    }
}
