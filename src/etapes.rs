// ══════════════════════════════════════════════════════════════════
// etapes.rs — Le jeu se dévoile petit à petit
//
// Une nouvelle nation ne voit d'abord que l'essentiel : bâtir. Chaque
// objectif atteint ouvre la suite (recherche, troupes, marché, diplomatie…).
// Sans l'objectif, le temps finit par l'ouvrir : personne ne reste bloqué,
// et tout est visible avant la fin de la protection des 7 jours.
//
// Ce n'est qu'une affaire d'affichage (static/js/etapes.js cache ce qui
// n'est pas encore ouvert) : les règles sont les mêmes pour tout le monde.
// ══════════════════════════════════════════════════════════════════
use crate::monde::{Monde, Pays};
use serde_json::{json, Value};

/// Dernière étape : tout est visible.
pub const TOUT: u8 = 8;
/// À partir de cette étape, des décisions arrivent (strategie.rs).
pub const GOUVERNER: u8 = 6;
/// Durée maximale de chaque étape, en heures.
const DELAIS: [f64; 7] = [0.5, 2.0, 5.0, 10.0, 20.0, 36.0, 60.0];
/// Temps minimum entre deux ouvertures (secondes) : une nouveauté à la fois.
const PAUSE: i64 = 60;

/// Anciennes sauvegardes : ces joueurs connaissent déjà tout.
pub fn tout() -> u8 {
    TOUT
}

/// Où en est l'objectif de l'étape : (fait, à faire).
fn objectif(p: &Pays) -> (f64, f64) {
    let n = |b: &str| p.nb_bat.get(b).copied().unwrap_or(0) as f64;
    match p.etape {
        1 => (p.nb_bat.iter().filter(|(b, _)| b.as_str() != "capitale").map(|(_, &x)| x as f64).sum(), 2.0),
        2 => (p.techs.len() as f64, 1.0),
        3 => (n("caserne"), 1.0),
        4 => (n("usine") + n("raffinerie"), 1.0),
        5 => (p.techs.len() as f64, 4.0),
        6 => (if p.strat.politiques.is_empty() && p.strat.ambition.is_empty() { 0.0 } else { 1.0 }, 1.0),
        7 => (p.techs.len() as f64, 10.0),
        _ => (1.0, 1.0),
    }
}

fn limite(p: &Pays) -> i64 {
    p.etape_depuis + (DELAIS.get(p.etape as usize - 1).copied().unwrap_or(0.0) * 3600.0) as i64
}

pub fn evoluer(m: &mut Monde, dt: f64) {
    if m.temps.floor() == (m.temps - dt).floor() {
        return;
    }
    avancer(m, chrono::Utc::now().timestamp());
}

fn avancer(m: &mut Monde, maint: i64) {
    for p in m.pays.values_mut().filter(|p| !p.elimine && p.etape < TOUT) {
        p.etape = p.etape.max(1);
        let (fait, but) = objectif(p);
        if (fait >= but && maint - p.etape_depuis >= PAUSE) || maint >= limite(p) {
            p.etape += 1;
            p.etape_depuis = maint;
        }
    }
}

/// Le joueur connaît déjà le jeu : tout s'ouvre.
pub fn tout_ouvrir(m: &mut Monde, pid: u32) -> Result<String, String> {
    m.pays.get_mut(&pid).ok_or("Pays introuvable.")?.etape = TOUT;
    Ok("Tout le jeu est ouvert.".into())
}

pub fn vue(p: &Pays) -> Value {
    if p.etape >= TOUT {
        return Value::Null;
    }
    let (fait, but) = objectif(p);
    json!({ "fait": fait.min(but), "but": but, "limite": limite(p) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, BASE_ID};
    use crate::jeu::{self, Regles};

    #[test]
    fn le_jeu_se_devoile_par_objectif_ou_avec_le_temps() {
        let r = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 1, &r);
        let a = jeu::pays_du_joueur(&m, BASE_ID).unwrap();
        let t = m.pays[&a].etape_depuis;
        assert_eq!(m.pays[&a].etape, 1);
        avancer(&mut m, t + PAUSE);
        assert_eq!(m.pays[&a].etape, 1, "rien de construit");
        m.pays.get_mut(&a).unwrap().nb_bat.insert("mine".into(), 2);
        avancer(&mut m, t + PAUSE - 1);
        assert_eq!(m.pays[&a].etape, 1, "une nouveaute a la fois");
        avancer(&mut m, t + PAUSE);
        assert_eq!(m.pays[&a].etape, 2);
        // Sans rien faire, tout s'ouvre avant la fin de la protection.
        let mut t2 = t + PAUSE;
        while m.pays[&a].etape < TOUT {
            t2 += 600;
            avancer(&mut m, t2);
        }
        assert!(t2 - t < 6 * 86_400, "{} jours", (t2 - t) / 86_400);
        assert!(vue(&m.pays[&a]).is_null());
    }

    #[test]
    fn une_ancienne_sauvegarde_garde_tout() {
        let r = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 1, &r);
        let a = jeu::pays_du_joueur(&m, BASE_ID).unwrap();
        let mut v = serde_json::to_value(&m.pays[&a]).unwrap();
        v.as_object_mut().unwrap().remove("etape");
        let p: Pays = serde_json::from_value(v).unwrap();
        assert_eq!(p.etape, TOUT);
    }
}
