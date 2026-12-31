// ══════════════════════════════════════════════════════════════════
// vue.rs — Ce que chaque joueur a le droit de voir
// Le serveur ne diffuse jamais l'etat brut : chaque client recoit sa
// propre vue (brouillard de guerre, compositions d'armees masquees,
// canaux de chat de son bloc uniquement).
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::fabrication as fab;
use crate::jeu::{self, Bilan};
use crate::monde::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// Ce qu'un client a deja recu (pour n'envoyer que les nouveautes).
#[derive(Default, Clone)]
pub struct Suivi {
    pub rev: u64,
    pub evt: i64,
    pub chat: u64,
    pub premier: bool,
    /// Dernier point d'historique de population envoye (unix).
    pub histo: f64,
    /// Empreinte de la derniere vision envoyee.
    pub vision: u64,
    /// Derniere version des routes envoyee.
    pub routes: u64,
}

pub struct Visions {
    pub vue: HashMap<u32, Vec<bool>>,
    pub radar: HashMap<u32, Vec<bool>>,
}

/// Vision des nations des joueurs connectes (et de leurs allies de bloc)
/// seulement : la carte compte des millions de cases.
pub fn visions(m: &Monde, bl: &HashMap<u32, Bilan>, pour: &std::collections::HashSet<u32>) -> Visions {
    let n = m.cases.len();
    let _ = bl;
    // Nations a calculer : les connectees et les membres de leurs blocs.
    let mut calc: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for &pid in pour {
        calc.insert(pid);
        if let Some(b) = m.pays.get(&pid).and_then(|p| p.bloc).and_then(|b| m.blocs.get(&b)) {
            calc.extend(b.membres.iter().copied());
        }
    }
    calc.retain(|id| m.pays.get(id).map(|p| !p.elimine).unwrap_or(false));
    let mut vue: HashMap<u32, Vec<bool>> = HashMap::new();
    let mut radar: HashMap<u32, Vec<bool>> = HashMap::new();
    if calc.is_empty() {
        return Visions { vue, radar };
    }
    for &id in &calc {
        vue.insert(id, vec![false; n]);
        radar.insert(id, vec![false; n]);
    }
    let bonus = |pid: u32| -> i64 {
        if m.pays.get(&pid).map(|p| p.a("dip_renseignement")).unwrap_or(false) { 1 } else { 0 }
    };
    // Satellites d'observation : pays vise -> pays qui le voient en entier.
    let mut observe: HashMap<u32, Vec<u32>> = HashMap::new();
    for &id in &calc {
        for c in crate::satellites::observes(m, id) {
            observe.entry(c).or_default().push(id);
        }
    }
    for (i, c) in m.cases.iter().enumerate() {
        let Some(o) = c.proprio else { continue };
        if !observe.is_empty() {
            for id in observe.get(&o).into_iter().flatten() {
                vue.get_mut(id).unwrap()[i] = true;
            }
        }
        let Some(v) = vue.get_mut(&o) else { continue };
        let r = m.portee(1.0 + bonus(o) as f64);
        for k in m.rayon(i, r) {
            v[k] = true;
        }
        if c.bat.as_deref() == Some("radar") && (c.irradiee as f64) <= m.temps {
            let rr = m.portee(10.0 * (c.niv as f64).max(1.0));
            let zone = m.rayon(i, rr);
            for &k in &zone {
                v[k] = true;
            }
            if let Some(rd) = radar.get_mut(&o) {
                for k in zone {
                    rd[k] = true;
                }
            }
        }
    }
    for mi in m.missions.values() {
        let Some(v) = vue.get_mut(&mi.proprio) else { continue };
        for k in m.rayon(mi.cible, m.portee(1.0)) {
            v[k] = true;
        }
    }
    // Les membres d'un bloc partagent leur vision et leurs radars.
    for b in m.blocs.values() {
        if !b.membres.iter().any(|id| vue.contains_key(id)) {
            continue;
        }
        let mut v = vec![false; n];
        let mut r = vec![false; n];
        for id in &b.membres {
            if let Some(x) = vue.get(id) {
                for k in 0..n {
                    v[k] |= x[k];
                }
            }
            if let Some(x) = radar.get(id) {
                for k in 0..n {
                    r[k] |= x[k];
                }
            }
        }
        for id in &b.membres {
            if vue.contains_key(id) {
                vue.insert(*id, v.clone());
                radar.insert(*id, r.clone());
            }
        }
    }
    Visions { vue, radar }
}

/// Vision compressee : longueurs des suites alternees (cachee, visible,
/// cachee...), en commencant par « cachee ».
fn suites(v: &[bool]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut courant = false;
    let mut n = 0u32;
    for &b in v {
        if b == courant {
            n += 1;
        } else {
            out.push(n);
            courant = b;
            n = 1;
        }
    }
    out.push(n);
    out
}

#[allow(dead_code)]
fn hex_bits(v: &[bool]) -> String {
    let mut s = String::with_capacity(v.len() / 4 + 1);
    for chunk in v.chunks(4) {
        let mut x = 0u8;
        for (i, b) in chunk.iter().enumerate() {
            if *b {
                x |= 1 << i;
            }
        }
        s.push(std::char::from_digit(x as u32, 16).unwrap());
    }
    s
}

pub fn init(m: &Monde, nom: &str, admin: bool, vitesse: f64, vex_url: &str) -> String {
    // Tout est compresse par suites (rle_b64) : la carte fine compte des
    // millions de cases, surtout de l'ocean.
    let terrain = rle_b64(&m.cases.iter().map(|c| c.terrain).collect::<Vec<_>>());
    let depot = rle_b64(&m.cases.iter().map(|c| c.depot).collect::<Vec<_>>());
    let cotes = rle_b64(&(0..m.cases.len()).map(|i| m.est_cote(i) as u8).collect::<Vec<_>>());
    let monde_reel = if m.monde_reel {
        // Gisements de chaque vrai pays (petrole, commun, radioactif, rare).
        let mut gis = vec![[0u32; 4]; crate::monde::pays_reels().len() + 1];
        for (i, c) in m.cases.iter().enumerate() {
            let k = match c.depot { D_PETROLE => 0, D_METAL => 1, D_URANIUM => 2, D_TERRES_RARES => 3, _ => continue };
            gis[m.region(i) as usize][k] += 1;
        }
        // Seulement les pays jouables (assez grands).
        let pays: Vec<Value> = crate::monde::pays_reels()
            .iter()
            .enumerate()
            .filter(|(k, _)| m.pays_reel_jouable(*k as u8 + 1))
            .map(|(k, p)| json!({ "k": k + 1, "code": p.code, "nom": p.nom, "capitale": m.capitales_reelles.get(k + 1), "gisements": gis[k + 1] }))
            .collect();
        json!({ "pays": pays, "regions": rle_b64(&m.regions) })
    } else {
        Value::Null
    };
    // Religion (un octet) et habitants (un octet, echelle log2 x 16) de
    // chaque case, en base64.
    let (religions, habitants) = {
        let r: Vec<u8> = m.cases.iter().map(|c| c.rel).collect();
        let h: Vec<u8> = m.cases.iter().map(|c| ((1.0 + c.hab.max(0.0) as f64).log2() * 16.0).round().min(255.0) as u8).collect();
        (rle_b64(&r), rle_b64(&h))
    };
    json!({
        "t": "init",
        "religions": religions,
        "habitants": habitants,
        "joueur": { "nom": nom, "admin": admin },
        "vitesse": vitesse,
        "vex_url": vex_url,
        "carte": { "largeur": m.largeur, "hauteur": m.hauteur, "terrain": terrain, "depot": depot, "cotes": cotes },
        // Carte du monde : vrais pays (index k -> pays_reels[k - 1]) et vrai
        // pays de chaque case (un octet par case, en base64).
        "monde_reel": monde_reel,
        "defs": {
            "ressources": RESSOURCES,
            "terrains": TERRAINS,
            "depots": DEPOTS,
            "batiments": BATIMENTS,
            "unites": UNITES,
            "familles": FAMILLES.iter().copied().collect::<HashMap<_, _>>(),
            "techs": TECHS.iter().map(|t| { let mut v = json!(t); v["cout"] = json!(cout_tech(t)); v }).collect::<Vec<_>>(),
            "tech_finale": jeu::TECH_FINALE,
            "qualifs": crate::entrainement::QUALIFS,
            "missiles": crate::missiles::MISSILES,
            "ogives": crate::missiles::OGIVES,
            "mobiles": crate::missiles::MOBILES,
            "rayon_flotte": m.portee(crate::missiles::RAYON_FLOTTE),
            "rayon_sous_marins": m.portee(crate::missiles::RAYON_SOUS_MARINS),
            "programmes": crate::entrainement::PROGRAMMES,
            "niveaux": crate::entrainement::NIVEAUX,
            "portee_para": m.portee(crate::entrainement::PORTEE_PARA),
            "duree_finale": jeu::DUREE_FINALE,
            "ameliorations": AMELIORATIONS,
            "branches": BRANCHES.iter().map(|(id, nom, icone, couleur)| json!({"id": id, "nom": nom, "icone": icone, "couleur": couleur})).collect::<Vec<_>>(),
            "specialisations": SPECIALISATIONS,
            "couleurs": COULEURS_PAYS,
            "emblemes": EMBLEMES,
            "minerais": fab::MINERAIS,
            "elements": fab::ELEMENTS.iter().map(|e| {
                let (minerai, qte, temps) = fab::recette_raffinage(e.id).unwrap_or(("", 0.0, 0.0));
                json!({"z": e.z, "id": e.id, "nom": e.nom, "categorie": e.categorie, "prix": fab::prix_objet(e.id),
                    "demi_vie": fab::demi_vie(e), "minerai": minerai, "qte": qte, "temps": temps})
            }).collect::<Vec<_>>(),
            "produits": fab::tous_produits().map(|p| {
                let mut v = serde_json::to_value(p).unwrap_or(Value::Null);
                let o = v.as_object_mut().unwrap();
                o.insert("prix".into(), json!(fab::prix_objet(p.id)));
                if let Some(e) = fab::effet_de(p.id) {
                    o.insert("effet".into(), json!({ "type": e.effet, "texte": fab::texte_effet(e), "par_unite": e.par_unite, "max": e.max }));
                }
                v
            }).collect::<Vec<_>>(),
            "index_minerais": fab::MINERAIS.iter().map(|mi| (mi.id, fab::index_minerai(mi.id))).collect::<HashMap<_, _>>(),
            "troupes": { "cout_neutre": crate::front::COUT_NEUTRE / (m.echelle() * m.echelle()), "portee_bateau": m.portee(crate::front::PORTEE_BATEAU as f64), "portee_cote": m.portee(crate::front::PORTEE_COTE as f64) },
            "echelle": m.echelle(),
            "religions": crate::demographie::RELIGIONS,
            "regimes": crate::opinion::NOMS_REGIMES,
            "demographie": { "emplois_par_niveau": crate::demographie::EMPLOIS_PAR_NIVEAU, "prime_max": crate::demographie::PRIME_MAX, "age_actif": crate::demographie::AGE_ACTIF, "age_retraite": crate::demographie::AGE_RETRAITE },
            "file_fabrication": jeu::FILE_FABRICATION,
            "lignes_max": jeu::LIGNES_MAX,
            "prix_plan": jeu::PRIX_PLAN,
            "strategie": crate::strategie::defs(),
            "conseil": crate::diplomatie::defs(),
            "generaux": crate::generaux::defs(),
            "satellites": crate::satellites::SATELLITES,
        }
    })
    .to_string()
}

fn vue_armee(a: &Armee, niveau: u8) -> Value {
    // niveau 2 = proprietaire, 1 = allie ou renseigne, 0 = etranger
    let dom = jeu::domaine(a);
    let total: u32 = a.unites.values().sum();
    let principal = a
        .unites
        .iter()
        .max_by(|x, y| {
            let px = *x.1 as f64 * unite(x.0).map(|u| u.puissance).unwrap_or(1.0);
            let py = *y.1 as f64 * unite(y.0).map(|u| u.puissance).unwrap_or(1.0);
            px.partial_cmp(&py).unwrap()
        })
        .map(|x| x.0.clone())
        .unwrap_or_default();
    let mut o = json!({
        "id": a.id,
        "proprio": a.proprio,
        "case": a.case,
        "dom": dom,
        "principal": principal,
        "progres": a.progres,
        "prochaine": a.chemin.first(),
        "assaut": a.assaut,
        "vitesse": jeu::vitesse_armee(a),
    });
    let map = o.as_object_mut().unwrap();
    if niveau >= 1 {
        map.insert("unites".into(), json!(a.unites));
        map.insert("nom".into(), json!(a.nom));
        map.insert("total".into(), json!(total));
    } else {
        // Estimation grossiere : arrondi a 5 pres.
        let approx = ((total as f64 / 5.0).round() * 5.0).max(5.0) as u32;
        map.insert("estimation".into(), json!(approx));
    }
    if niveau >= 2 {
        map.insert("chemin".into(), json!(a.chemin));
        map.insert("bombarde".into(), json!(a.bombarde));
        let blessures: f64 = a.blessures.values().sum();
        map.insert("blessures".into(), json!(blessures));
    }
    o
}

pub fn pays_publics(m: &Monde, bl: &HashMap<u32, Bilan>) -> Vec<Value> {
    let maint = chrono::Utc::now().timestamp();
    m.pays
        .values()
        .map(|p| {
            let b = bl.get(&p.id).cloned().unwrap_or_default();
            json!({
                "id": p.id,
                "nom": p.nom,
                "joueur": p.joueur,
                "couleur": p.couleur,
                "embleme": p.embleme,
                "devise": p.devise,
                "spe": p.spe,
                "capitale": p.capitale,
                "pays_reel": p.pays_reel,
                "regime": p.regime,
                "bloc": p.bloc,
                "elimine": p.elimine,
                "protection": (p.protection - maint).max(0),
                "cases": b.cases,
                "pop": p.pop.round(),
                "score": jeu::scores(p, &b)["global"],
                "cree": p.cree,
                "actif": p.actif,
                "medailles": p.strat.medailles,
                "ambition": p.strat.ambition,
                "politiques": p.strat.politiques,
            })
        })
        .collect()
}

pub fn classement(m: &Monde, bl: &HashMap<u32, Bilan>) -> Vec<Value> {
    m.pays
        .values()
        .filter(|p| !p.elimine)
        .map(|p| {
            let b = bl.get(&p.id).cloned().unwrap_or_default();
            json!({ "id": p.id, "scores": jeu::scores(p, &b) })
        })
        .collect()
}

pub struct Contexte<'a> {
    pub m: &'a Monde,
    pub bl: &'a HashMap<u32, Bilan>,
    pub vis: &'a Visions,
    /// Liste publique des pays / blocs / classement, pre-calculee une
    /// fois par tick et partagee par tous les clients.
    pub publics: Option<&'a Value>,
}

pub fn etat(ctx: &Contexte, pid: Option<u32>, suivi: &mut Suivi) -> String {
    let m = ctx.m;
    let premier = !suivi.premier;
    suivi.premier = true;

    // ── Cases modifiees ──
    // Cases modifiees : par le journal (sans parcourir toute la carte), ou
    // par un parcours complet si ce client est trop en retard.
    let depuis_journal = m.journal.front().map(|&(r, _)| r <= suivi.rev + 1).unwrap_or(m.rev <= suivi.rev);
    let indices: Vec<usize> = if depuis_journal && suivi.rev > 0 {
        let mut v: Vec<usize> = m.journal.iter().rev().take_while(|&&(r, _)| r > suivi.rev).map(|&(_, i)| i).collect();
        v.sort_unstable();
        v.dedup();
        v
    } else {
        (0..m.cases.len()).filter(|&i| m.cases[i].rev as u64 > suivi.rev).collect()
    };
    let cases: Vec<Value> = indices
        .into_iter()
        .map(|i| (i, &m.cases[i]))
        .map(|(i, c)| {
            json!([
                i,
                c.proprio.map(|x| x as i64).unwrap_or(-1),
                c.bat.as_deref().unwrap_or(""),
                c.niv,
                if (c.irradiee as f64) > m.temps { 1 } else { 0 },
                // Terrain : change seulement sous un cratere d'antimatiere.
                c.terrain,
                c.rel
            ])
        })
        .collect();
    suivi.rev = m.rev;

    let moi_p = pid.and_then(|id| m.pays.get(&id));
    let bloc = moi_p.and_then(|p| p.bloc);
    let renseigne = moi_p.map(|p| p.a("dip_renseignement")).unwrap_or(false);
    let vue = pid.and_then(|id| ctx.vis.vue.get(&id));
    let radar = pid.and_then(|id| ctx.vis.radar.get(&id));

    // ── Armees visibles ──
    let mut armees = Vec::new();
    if let Some(pid) = pid {
        for a in m.armees.values() {
            let niveau = if a.proprio == pid {
                2
            } else if m.meme_bloc(pid, a.proprio) {
                1
            } else {
                let visible = vue.map(|v| v[a.case]).unwrap_or(false);
                if !visible {
                    continue;
                }
                let furtive = a.unites.keys().all(|t| unite(t).map(|u| u.furtif).unwrap_or(false));
                if furtive && !radar.map(|r| r[a.case]).unwrap_or(false) {
                    continue;
                }
                if renseigne { 1 } else { 0 }
            };
            armees.push(vue_armee(a, niveau));
        }
    }

    // ── Missions et missiles ──
    let missions: Vec<Value> = m
        .missions
        .values()
        .filter(|mi| match pid {
            Some(p) => mi.proprio == p || m.meme_bloc(p, mi.proprio) || m.cases[mi.cible].proprio == Some(p) || vue.map(|v| v[mi.cible]).unwrap_or(false),
            None => false,
        })
        .map(|mi| {
            let mine = pid.map(|p| p == mi.proprio).unwrap_or(false);
            json!({
                "id": mi.id, "proprio": mi.proprio, "base": mi.base, "cible": mi.cible,
                "retour": mi.retour, "progres": mi.progres, "duree": mi.duree,
                "unites": if mine { json!(mi.unites) } else { Value::Null },
            })
        })
        .collect();
    // Offensives : les siennes, et celles qui visent son territoire.
    let attaques: Vec<Value> = m
        .attaques
        .values()
        .filter(|a| pid.is_some() && (Some(a.de) == pid || a.cible == pid))
        .map(|a| {
            let att = Some(a.de) == pid;
            let arr = |x: f64| (x * 100.0).round() / 100.0;
            json!({"id": a.id, "de": a.de, "cible": a.cible, "troupes": a.troupes.floor(), "vise": a.vise, "prises": a.prises,
                "bateau": a.bateau.map(|(c, r)| json!({"case": c, "reste": r})),
                "defense": a.defense.floor(), "auto": a.defense_voulue.is_none(), "posture_att": a.posture_att, "posture_def": a.posture_def,
                "mat": if att { json!(a.mat_att) } else { json!(a.mat_def) },
                "pertes_att": a.pertes_att.round(), "pertes_def": a.pertes_def.round(), "reprises": a.reprises, "front": a.front,
                "forces": a.forces.iter().map(|&x| arr(x)).collect::<Vec<_>>(), "serie": a.serie, "debut": a.debut})
        })
        .collect();
    let missiles: Vec<Value> = m
        .missiles
        .values()
        // Les tirs ennemis pas encore detectes ne se voient pas.
        .filter(|x| x.vu || Some(x.proprio) == pid || m.cases[x.cible].proprio != pid)
        .map(|x| json!({"id": x.id, "proprio": x.proprio, "genre": x.genre, "depart": x.depart, "cible": x.cible, "progres": x.progres, "duree": x.duree}))
        .collect();

    // ── Evenements et chat ──
    let evts: Vec<&Evenement> = m
        .evenements
        .iter()
        .filter(|e| e.t > suivi.evt && (e.pays.is_none() || e.pays == pid))
        .collect();
    let evts: Vec<&Evenement> = if premier { evts.into_iter().rev().take(80).rev().collect() } else { evts };
    if let Some(e) = m.evenements.back() {
        suivi.evt = suivi.evt.max(e.t);
    }
    let canal_bloc = bloc.map(|b| format!("bloc:{}", b));
    let chat: Vec<&MessageChat> = m
        .chat
        .iter()
        .filter(|c| c.id > suivi.chat && (c.canal == "global" || Some(&c.canal) == canal_bloc.as_ref()))
        .collect();
    let chat: Vec<&MessageChat> = if premier { chat.into_iter().rev().take(100).rev().collect() } else { chat };
    suivi.chat = m.prochain_msg;

    // ── Relations ──
    let mut relations = Map::new();
    let mut propositions = Vec::new();
    if let Some(pid) = pid {
        for (k, r) in &m.relations {
            let mut it = k.split('-').filter_map(|x| x.parse::<u32>().ok());
            let (a, b) = (it.next().unwrap_or(0), it.next().unwrap_or(0));
            let autre = if a == pid { b } else if b == pid { a } else { continue };
            let etat = match r.etat {
                Etat::Paix => "paix",
                Etat::Guerre => "guerre",
                Etat::Pna => "pna",
            };
            relations.insert(autre.to_string(), json!({"etat": etat, "depuis": r.depuis, "jusqu": r.jusqu,
                "prises": if pid < autre { r.prises } else { [r.prises[1], r.prises[0]] }}));
        }
        for p in &m.propositions {
            if p.a == pid || p.de == pid {
                propositions.push(json!(p));
            }
        }
    }

    // ── Mon pays ──
    let moi = match moi_p {
        Some(p) => {
            let b = ctx.bl.get(&p.id).cloned().unwrap_or_default();
            let mut v = serde_json::to_value(p).unwrap_or(Value::Null);
            let o = v.as_object_mut().unwrap();
            o.insert("bilan".into(), json!(b));
            o.insert("scores".into(), jeu::scores(p, &b));
            o.insert("choix".into(), crate::strategie::vue(p, &b));
            o.insert("objectif".into(), crate::etapes::vue(p));
            o.insert("invitations".into(), crate::invitations::vue(m, p.id));
            if let Some(s) = crate::vassaux::suzerain(m, p.id) {
                o.insert("suzerain".into(), json!(s));
                o.insert("rancon".into(), json!(crate::vassaux::rancon(&b)));
            }
            o.insert("generaux_max".into(), json!(crate::generaux::places(p)));
            o.insert("general_prix".into(), json!(crate::generaux::prix(p)));
            o.insert("satellites_max".into(), json!(crate::satellites::places(p)));
            if !p.satellites.is_empty() {
                o.insert("renseignements".into(), crate::satellites::renseignements(m, p.id));
            }
            if let Some(f) = m.blocus.iter().find(|x| x.de == p.id) {
                o.insert("flotte".into(), json!(f.flotte));
            }
            o.insert("voix".into(), json!(crate::diplomatie::voix(p, &b)));
            o.insert("accords_max".into(), json!(crate::diplomatie::accords_max(p)));
            o.insert(
                "mods".into(),
                json!({
                    "siderurgie": p.niv("siderurgie"),
                    "robotique": p.niv("robotique"),
                    "logistique": p.niv("logistique"),
                    "niv_max": jeu::niveau_max(p),
                    "frais": jeu::frais_marche(p) + if crate::marine::bloque(m, p.id).is_some() { crate::marine::FRAIS } else { 0.0 },
                    "mondialisation": p.a("eco_mondialisation"),
                }),
            );
            v
        }
        None => Value::Null,
    };

    // Revoltes : les siennes en detail, celles des autres (zone seulement).
    let revoltes: Vec<Value> = m
        .revoltes
        .values()
        .map(|r| {
            let mien = Some(r.pays) == pid;
            json!({ "id": r.id, "pays": r.pays, "cases": r.cases, "religion": r.religion, "populaire": r.populaire, "limite": r.limite, "debut": r.debut,
                "rebelles": if mien { json!(r.rebelles.round()) } else { Value::Null },
                "forces": if mien { json!(r.forces.round()) } else { Value::Null }, "auto": r.auto })
        })
        .collect();
    // Historique de population : seulement les nouveaux points.
    let histo: Vec<Vec<f64>> = pid
        .and_then(|id| m.histos.get(&id))
        .map(|h| h.iter().filter(|x| x.first().copied().unwrap_or(0.0) > suivi.histo).cloned().collect())
        .unwrap_or_default();
    if let Some(x) = histo.last() {
        suivi.histo = x[0];
    }

    // Vision : seulement quand elle change (compressee en suites).
    let vision: Option<Value> = {
        let v = vue.map(|v| suites(v));
        let h = {
            use std::hash::{Hash, Hasher};
            let mut st = std::collections::hash_map::DefaultHasher::new();
            v.hash(&mut st);
            st.finish()
        };
        if premier || h != suivi.vision {
            suivi.vision = h;
            Some(v.map(|x| json!(x)).unwrap_or(Value::Null))
        } else {
            None
        }
    };
    let mut out = json!({
        "t": "etat",
        "revoltes": revoltes,
        "histo": histo,
        "temps": m.temps,
        "now": chrono::Utc::now().timestamp_millis(),
        "cases": cases,
        "moi": moi,
        "vision": Value::Null,
        "armees": armees,
        "missions": missions,
        "missiles": missiles,
        "attaques": attaques,
        "relations": relations,
        "propositions": propositions,
        "evenements": evts,
        "chat": chat,
        "effets": m.effets,
        "nuages": m.nuages.iter().map(|n| json!({ "id": n.id, "case": n.case })).collect::<Vec<_>>(),
        "trous_noirs": m.trous_noirs.iter().map(|t| json!({ "id": t.id, "case": t.case, "rayon": t.rayon })).collect::<Vec<_>>(),
        "prix": m.prix,
        // Change avec « Nouvelle carte » (admin) : les clients rechargent.
        "graine": m.graine,
        "cours": m.cours,
    });
    if let Some(p) = ctx.publics {
        out.as_object_mut().unwrap().insert("publics".into(), p.clone());
    }
    let o = out.as_object_mut().unwrap();
    if m.routes_rev != suivi.routes {
        o.insert("routes".into(), json!(crate::routes::vue(m, suivi.routes)));
        suivi.routes = m.routes_rev;
    }
    match vision {
        Some(v) => {
            o.insert("vision".into(), v);
        }
        None => {
            o.remove("vision");
        }
    }
    out.to_string()
}

pub fn publics(m: &Monde, bl: &HashMap<u32, Bilan>) -> Value {
    json!({
        "pays": pays_publics(m, bl),
        "blocs": m.blocs.values().collect::<Vec<_>>(),
        "classement": classement(m, bl),
        "diplo": crate::diplomatie::vue(m),
        "semaine": crate::equilibre::vue(m, bl),
        "blocus": crate::marine::vue(m),
        "gazette": m.gazette.numero,
    })
}
