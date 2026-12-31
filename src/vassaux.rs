// ══════════════════════════════════════════════════════════════════
// vassaux.rs — Capitulation, vassaux et suzerains
//
// Une guerre peut finir par une capitulation : le perdant l'accepte ou la
// propose (jamais imposee, meme capitale tombee). Il garde son pays, mais :
// - il verse 10 % de ses credits a son suzerain, chaque minute ;
// - il le suit dans ses nouvelles guerres, et le suzerain le defend ;
// - il ne declare plus de guerre et n'a plus d'alliance a lui.
// Il se libere en payant une rancon ou en se revoltant (la guerre reprend).
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::jeu::Bilan;
use crate::monde::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

#[derive(Serialize, Deserialize, Clone)]
pub struct Lien {
    pub suzerain: u32,
    pub vassal: u32,
    pub depuis: i64,
}

/// Part des credits produits par le vassal, versee au suzerain.
pub const TRIBUT: f64 = 0.10;
/// Rancon : dix jours de tribut.
const JOURS_RANCON: f64 = 10.0;
const RANCON_MIN: f64 = 20_000.0;

pub fn suzerain(m: &Monde, pid: u32) -> Option<u32> {
    m.diplo.vassaux.iter().find(|l| l.vassal == pid).map(|l| l.suzerain)
}

pub fn vassaux(m: &Monde, pid: u32) -> Vec<u32> {
    m.diplo.vassaux.iter().filter(|l| l.suzerain == pid).map(|l| l.vassal).collect()
}

/// Meme camp : suzerain et vassal, ou deux vassaux du meme suzerain.
pub fn lies(m: &Monde, a: u32, b: u32) -> bool {
    if m.diplo.vassaux.is_empty() || a == b {
        return false;
    }
    let (sa, sb) = (suzerain(m, a), suzerain(m, b));
    sa == Some(b) || sb == Some(a) || (sa.is_some() && sa == sb)
}

pub fn rancon(b: &Bilan) -> f64 {
    (b.prod[CR].max(0.0) * TRIBUT * 1440.0 * JOURS_RANCON).max(RANCON_MIN).round()
}

/// Verse les tributs (apres le commerce).
pub fn tributs(m: &Monde, bl: &mut HashMap<u32, Bilan>) {
    for l in &m.diplo.vassaux {
        let Some(v) = bl.get(&l.vassal).map(|b| (b.prod[CR].max(0.0) * TRIBUT * 100.0).round() / 100.0) else { continue };
        if !bl.contains_key(&l.suzerain) {
            continue;
        }
        for (qui, signe) in [(l.vassal, -1.0), (l.suzerain, 1.0)] {
            let b = bl.get_mut(&qui).unwrap();
            b.tribut += signe * v;
            b.prod[CR] += signe * v;
        }
    }
}

/// La capitulation de `vassal` devant `suz` est-elle possible ?
pub fn possible(m: &Monde, suz: u32, vassal: u32) -> Result<(), String> {
    if let Some(s) = suzerain(m, suz) {
        return Err(format!("{} est lui-même vassal de {} : il ne peut pas avoir de vassal.", m.nom_pays(suz), m.nom_pays(s)));
    }
    if let Some(s) = suzerain(m, vassal) {
        return Err(format!("{} est déjà vassal de {}.", m.nom_pays(vassal), m.nom_pays(s)));
    }
    Ok(())
}

pub fn soumettre(m: &mut Monde, suz: u32, vassal: u32) -> Result<String, String> {
    possible(m, suz, vassal)?;
    crate::jeu::quitter_bloc(m, vassal);
    // Ses propres vassaux sont liberes.
    m.diplo.vassaux.retain(|l| l.suzerain != vassal);
    m.diplo.vassaux.push(Lien { suzerain: suz, vassal, depuis: chrono::Utc::now().timestamp() });
    m.diplo.embargos.retain(|e| !((e.de == suz && e.contre == vassal) || (e.de == vassal && e.contre == suz)));
    // Plus de guerre avec les autres vassaux du suzerain.
    for v in vassaux(m, suz) {
        treve(m, v, vassal);
    }
    Ok(format!(" {} capitule et devient vassal de {}.", m.nom_pays(vassal), m.nom_pays(suz)))
}

/// Arrete la guerre entre deux pays, avec la treve habituelle.
fn treve(m: &mut Monde, a: u32, b: u32) {
    if !m.en_guerre(a, b) {
        return;
    }
    let maint = chrono::Utc::now().timestamp();
    m.relations.insert(
        Monde::cle_rel(a, b),
        Relation { etat: Etat::Pna, depuis: maint, jusqu: maint + crate::diplomatie::TREVE, ..Default::default() },
    );
    m.propositions.retain(|x| !(x.genre == "paix" && ((x.de == a && x.a == b) || (x.de == b && x.a == a))));
}

/// Deux pays font la paix : leurs vassaux aussi.
pub fn paix(m: &mut Monde, a: u32, b: u32) {
    let (mut ca, mut cb) = (vassaux(m, a), vassaux(m, b));
    ca.push(a);
    cb.push(b);
    for &x in &ca {
        for &y in &cb {
            if x != y {
                treve(m, x, y);
            }
        }
    }
}

/// Un vassal ne negocie pas une guerre que son suzerain mene.
pub fn paix_separee(m: &Monde, de: u32, a: u32) -> Result<(), String> {
    if let Some(s) = suzerain(m, de).filter(|&s| m.en_guerre(s, a)) {
        return Err(format!("{}, votre suzerain, mène cette guerre : lui seul peut signer la paix.", m.nom_pays(s)));
    }
    if let Some(s) = suzerain(m, a).filter(|&s| m.en_guerre(s, de)) {
        return Err(format!("Ce pays est un vassal : faites la paix avec {}, son suzerain.", m.nom_pays(s)));
    }
    Ok(())
}

pub fn guerre_permise(m: &Monde, pid: u32, cible: u32) -> Result<(), String> {
    match suzerain(m, pid) {
        Some(s) if s == cible => return Err("C'est votre suzerain : proclamez votre indépendance (menu Diplomatie, onglet Vassaux).".into()),
        Some(_) => return Err("Un vassal ne déclare pas de guerre : c'est votre suzerain qui décide.".into()),
        None => {}
    }
    if suzerain(m, cible) == Some(pid) {
        return Err("C'est votre vassal : libérez-le d'abord.".into());
    }
    Ok(())
}

/// Pays entraines par une guerre de `pid` contre `cible` : le camp de
/// l'attaquant (ses vassaux) et celui du defenseur (son bloc, son suzerain
/// et leurs vassaux).
pub fn camps(m: &Monde, pid: u32, cible: u32) -> (Vec<u32>, Vec<u32>) {
    let mut att: BTreeSet<u32> = vassaux(m, pid).into_iter().collect();
    att.insert(pid);
    let mut def: BTreeSet<u32> = [cible].into();
    def.extend(suzerain(m, cible));
    let blocs: BTreeSet<u32> = def.iter().filter_map(|x| m.pays.get(x).and_then(|p| p.bloc)).collect();
    for b in blocs {
        if let Some(b) = m.blocs.get(&b) {
            def.extend(b.membres.iter().copied());
        }
    }
    for x in def.clone() {
        def.extend(vassaux(m, x));
    }
    def.retain(|&x| x == cible || (!att.contains(&x) && !m.meme_bloc(x, pid)));
    // La cible d'abord : c'est elle que le message annonce.
    let mut d = vec![cible];
    d.extend(def.into_iter().filter(|&x| x != cible));
    att.remove(&pid);
    let mut a = vec![pid];
    a.extend(att.into_iter().filter(|&x| x != cible && !m.meme_bloc(x, cible)));
    (a, d)
}

pub fn commande(m: &mut Monde, pid: u32, b: &Bilan, cmd: &Value) -> Result<String, String> {
    let maint = chrono::Utc::now().timestamp();
    let nom = m.nom_pays(pid);
    match cmd.get("action").and_then(|v| v.as_str()).unwrap_or("") {
        "vassal_liberer" => {
            let v = cmd.get("pays").and_then(|v| v.as_u64()).ok_or("Pays manquant.")? as u32;
            if suzerain(m, v) != Some(pid) {
                return Err("Ce pays n'est pas votre vassal.".into());
            }
            m.diplo.vassaux.retain(|l| l.vassal != v);
            let nv = m.nom_pays(v);
            m.evenement(None, "diplomatie", format!("{} rend sa liberté à {}.", nom, nv), None);
            Ok(format!("{} est de nouveau un pays libre.", nv))
        }
        "vassal_racheter" => {
            let s = suzerain(m, pid).ok_or("Vous n'êtes le vassal de personne.")?;
            let prix = rancon(b);
            if m.pays[&pid].res[CR] < prix {
                return Err(format!("Il faut {} crédits pour racheter votre liberté.", prix));
            }
            m.pays.get_mut(&pid).unwrap().res[CR] -= prix;
            if let Some(p) = m.pays.get_mut(&s) {
                p.res[CR] += prix;
            }
            m.diplo.vassaux.retain(|l| l.vassal != pid);
            m.relations.insert(
                Monde::cle_rel(pid, s),
                Relation { etat: Etat::Pna, depuis: maint, jusqu: maint + crate::diplomatie::TREVE, ..Default::default() },
            );
            let ns = m.nom_pays(s);
            m.evenement(None, "diplomatie", format!("{} rachète sa liberté à {} pour {} crédits.", nom, ns, prix), None);
            Ok("Vous êtes de nouveau un pays libre. Une trêve de 24 h commence.".into())
        }
        "vassal_revolte" => {
            let l = m.diplo.vassaux.iter().find(|l| l.vassal == pid).cloned().ok_or("Vous n'êtes le vassal de personne.")?;
            let reste = l.depuis + crate::diplomatie::TREVE - maint;
            if reste > 0 {
                return Err(format!("Le traité est encore trop récent : révolte possible dans {} h.", reste / 3600 + 1));
            }
            let s = l.suzerain;
            m.diplo.vassaux.retain(|l| l.vassal != pid);
            crate::diplomatie::guerre(m, pid, s);
            m.relations.insert(Monde::cle_rel(pid, s), Relation { etat: Etat::Guerre, depuis: maint, ..Default::default() });
            let ns = m.nom_pays(s);
            let cap = m.pays.get(&pid).map(|p| p.capitale);
            m.evenement(None, "guerre", format!("{} se révolte contre {} et proclame son indépendance !", nom, ns), cap);
            m.attaque(s, format!("Votre vassal {} se révolte : vous êtes en guerre !", nom), cap);
            Ok(format!("Indépendance proclamée : vous êtes en guerre contre {}.", ns))
        }
        _ => Err("Ordre inconnu.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, joueur, BASE_ID};
    use crate::jeu::{self, Regles};
    use serde_json::json;

    const REGLES: Regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };

    fn cmd(m: &mut Monde, qui: i64, v: Value) -> Result<String, String> {
        jeu::commande(m, &joueur(BASE_ID - qui), &v, &REGLES)
    }

    fn monde() -> (Monde, Vec<u32>) {
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 4, &REGLES);
        for p in m.pays.values_mut() {
            p.influence = 500.0;
        }
        let ids = (0..4).map(|k| jeu::pays_du_joueur(&m, BASE_ID - k).unwrap()).collect();
        (m, ids)
    }

    /// 0 bat 1, qui capitule.
    fn capitulation(m: &mut Monde, p: &[u32]) {
        cmd(m, 0, json!({"action": "guerre", "pays": p[1]})).unwrap();
        cmd(m, 0, json!({"action": "proposer", "pays": p[1], "genre": "paix", "clause": "vassalise"})).unwrap();
        assert!(suzerain(m, p[1]).is_none(), "rien sans l'accord du perdant");
        cmd(m, 1, json!({"action": "repondre", "pays": p[0], "genre": "paix", "accepte": true})).unwrap();
        assert_eq!(suzerain(m, p[1]), Some(p[0]));
        assert!(!m.en_guerre(p[0], p[1]));
    }

    #[test]
    fn capitulation_tribut_et_rancon() {
        let (mut m, p) = monde();
        let avant = jeu::bilans(&m);
        capitulation(&mut m, &p);
        let bl = jeu::bilans(&m);
        let t = bl[&p[0]].tribut;
        assert!(t > 0.0 && (bl[&p[1]].tribut + t).abs() < 1e-9);
        assert!((avant[&p[1]].prod[CR] - bl[&p[1]].prod[CR] - t).abs() < 1e-6);
        assert!(cmd(&mut m, 1, json!({"action": "guerre", "pays": p[2]})).is_err(), "un vassal ne declare pas de guerre");
        m.pays.get_mut(&p[1]).unwrap().res[CR] = 10.0;
        assert!(cmd(&mut m, 1, json!({"action": "vassal_racheter"})).is_err());
        m.pays.get_mut(&p[1]).unwrap().res[CR] = 1e7;
        cmd(&mut m, 1, json!({"action": "vassal_racheter"})).unwrap();
        assert!(suzerain(&m, p[1]).is_none() && m.pays[&p[1]].res[CR] < 1e7);
        assert!(cmd(&mut m, 0, json!({"action": "guerre", "pays": p[1]})).is_err(), "treve apres la rancon");
    }

    #[test]
    fn le_vassal_suit_la_guerre_puis_la_paix() {
        let (mut m, p) = monde();
        capitulation(&mut m, &p);
        cmd(&mut m, 0, json!({"action": "guerre", "pays": p[2]})).unwrap();
        assert!(m.en_guerre(p[1], p[2]), "il suit son suzerain");
        assert!(cmd(&mut m, 1, json!({"action": "proposer", "pays": p[2], "genre": "paix"})).is_err(), "pas de paix separee");
        cmd(&mut m, 2, json!({"action": "proposer", "pays": p[0], "genre": "paix"})).unwrap();
        cmd(&mut m, 0, json!({"action": "repondre", "pays": p[2], "genre": "paix", "accepte": true})).unwrap();
        assert!(!m.en_guerre(p[1], p[2]) && !m.en_guerre(p[0], p[2]));
        // On attaque le vassal : le suzerain le defend.
        cmd(&mut m, 3, json!({"action": "guerre", "pays": p[1]})).unwrap();
        assert!(m.en_guerre(p[0], p[3]));
    }

    #[test]
    fn revolte() {
        let (mut m, p) = monde();
        capitulation(&mut m, &p);
        assert!(cmd(&mut m, 1, json!({"action": "vassal_revolte"})).is_err(), "traite trop recent");
        m.diplo.vassaux[0].depuis -= 2 * 86_400;
        cmd(&mut m, 1, json!({"action": "vassal_revolte"})).unwrap();
        assert!(suzerain(&m, p[1]).is_none() && m.en_guerre(p[0], p[1]));
    }
}
