// ══════════════════════════════════════════════════════════════════
// jeu.rs — Regles du jeu
//   bilans()   : revenus, electricite, capacites de chaque pays
//   tick()     : avance la simulation de dt secondes de jeu
//   commande() : applique une action d'un joueur (validee ici, jamais
//                cote client)
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::demographie as demo;
use crate::fabrication::{self as fab, Fabrication};
use crate::front;
use crate::monde::*;
use rand::seq::SliceRandom;
use rand::Rng;
use serde::Serialize;
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

/// Intensite des combats : degats par seconde = attaque * K.
const K_COMBAT: f64 = 0.12;
/// Degats de bombardement pour perdre un niveau de batiment.
const DEGATS_NIVEAU: f64 = 300.0;
const DUREE_PROPOSITION: i64 = 3600;
const DUREE_PNA: i64 = 2 * 3600;
const TAILLE_MAX_BLOC: usize = 10;
const VASSAL_SANS_BLOC: &str = "Un vassal ne choisit pas ses alliances : retrouvez d'abord votre liberté.";

pub struct Regles {
    pub protection_s: i64,
    /// Vitesse du jeu : les durees annoncees aux joueurs sont en temps reel.
    pub vitesse: f64,
    /// Carte du monde reel (true) ou carte aleatoire (false) pour une
    /// « Nouvelle carte » de l'administration.
    pub monde_reel: bool,
    /// Largeur de la carte du monde (la hauteur suit les vraies proportions).
    pub largeur_monde: usize,
}

fn maintenant() -> i64 {
    chrono::Utc::now().timestamp()
}

// ══════════════════════════════════════════════════════════════════
// Bilans
// ══════════════════════════════════════════════════════════════════
#[derive(Default, Clone, Serialize)]
pub struct Bilan {
    pub cases: u32,
    pub niv: BTreeMap<String, u32>,
    pub prod: Res,
    pub conso: Res,
    pub elec_prod: f64,
    pub elec_cons: f64,
    pub elec_ratio: f64,
    pub recherche: f64,
    pub influence: f64,
    pub pop_cap: f64,
    pub stock: f64,
    pub capacite: u32,
    pub vitesse: f64,
    pub slots: usize,
    pub croissance: f64,
    pub puissance: f64,
    pub unites: BTreeMap<String, u32>,
    /// Reserve de troupes maximale (front.rs).
    pub troupes_max: f64,
    /// Niveau de la meilleure fabrique (complexite des recettes).
    pub fab_max: u8,
    /// Niveaux de carrieres par gisement : rien / rare / radioactif / meteorite.
    pub carrieres: [f64; 4],
    // ── Main-d'oeuvre (demographie.rs), en habitants ──
    pub enfants: f64,
    pub actifs: f64,
    pub retraites: f64,
    /// Soldats (reserve, offensives, maintien de l'ordre) et recrues.
    pub soldats: f64,
    pub recrues: f64,
    pub emplois: f64,
    pub travailleurs: f64,
    pub chomeurs: f64,
    /// Part des emplois pourvus (multiplie la production des batiments).
    pub travail: f64,
    pub duree_formation: f64,
    // ── Economie : TVA ──
    pub tva: f64,
    /// Part des actifs prets a travailler (baisse quand la TVA est trop haute).
    pub participation: f64,
    /// Employes des commerces et services (secteur prive).
    pub prive: f64,
    /// Activite taxable (credits/min) et ce que la TVA en preleve.
    pub activite: f64,
    pub recettes_tva: f64,
    /// Taux de chomage (0 a 1).
    pub chomage: f64,
    /// Habitants par religion (id, habitants).
    pub religions: Vec<(u8, f64)>,
    pub revoltes: u32,
    /// Greves (0 a 1) : part des actifs qui refusent de travailler en plus.
    pub greve: f64,
    // ── Armee (armee.rs) ──
    pub mult_attaque: f64,
    pub mult_defense: f64,
    /// Finesse de la carte (Monde::echelle).
    pub echelle: f64,
    pub equipage: f64,
    pub equipe: f64,
    // ── Strategie et diplomatie ──
    pub mods: crate::strategie::Mods,
    /// Credits/min des accords commerciaux, en tout et par partenaire.
    pub commerce: f64,
    pub partenaires: Vec<(u32, f64)>,
    /// Tribut verse (negatif) ou recu des vassaux (credits/min).
    pub tribut: f64,
}

impl Bilan {
    pub fn n(&self, b: &str) -> f64 {
        *self.niv.get(b).unwrap_or(&0) as f64
    }
}

pub fn bilans(m: &Monde) -> HashMap<u32, Bilan> {
    let e = m.echelle();
    let mut out: HashMap<u32, Bilan> = m.pays.keys().map(|&k| (k, Bilan { echelle: e, ..Default::default() })).collect();
    let mut accueil: HashMap<u32, f64> = HashMap::new();
    let mut religions: HashMap<u32, BTreeMap<u8, f64>> = HashMap::new();

    for (i, c) in m.cases.iter().enumerate() {
        let Some(p) = c.proprio else { continue };
        let Some(b) = out.get_mut(&p) else { continue };
        b.cases += 1;
        *accueil.entry(p).or_insert(0.0) += m.hab_base.get(i).copied().unwrap_or(0.0) as f64;
        *religions.entry(p).or_default().entry(c.rel).or_insert(0.0) += c.hab as f64;
        // Une case en revolte ou irradiee ne produit plus rien.
        if c.revolte {
            b.revoltes += 1;
            continue;
        }
        if (c.irradiee as f64) > m.temps {
            continue;
        }
        if let Some(bat) = &c.bat {
            *b.niv.entry(bat.to_string()).or_insert(0) += c.niv as u32;
            // La table de fabrication est dans le complexe industriel (et
            // dans les anciennes fabriques).
            if &**bat == "usine" {
                b.fab_max = b.fab_max.max(c.niv);
            }
            // Une carriere sur un gisement extrait le minerai de ce gisement.
            if &**bat == "carriere" {
                let k = match c.depot { D_TERRES_RARES => 1, D_URANIUM => 2, D_METEORITE => 3, _ => 0 };
                b.carrieres[k] += c.niv as f64;
            }
        }
    }
    for p in m.pays.values() {
        if let Some(b) = out.get_mut(&p.id) {
            for (t, n) in &p.materiel {
                *b.unites.entry(t.clone()).or_insert(0) += *n;
            }
        }
    }
    for a in m.armees.values() {
        if let Some(b) = out.get_mut(&a.proprio) {
            for (t, n) in &a.unites {
                *b.unites.entry(t.clone()).or_insert(0) += *n;
            }
        }
    }
    for f in &m.blocus {
        if let Some(b) = out.get_mut(&f.de) {
            for (t, n) in &f.flotte {
                *b.unites.entry(t.clone()).or_insert(0) += *n;
            }
        }
    }
    for mi in m.missions.values() {
        if let Some(b) = out.get_mut(&mi.proprio) {
            for (t, n) in &mi.unites {
                *b.unites.entry(t.clone()).or_insert(0) += *n;
            }
        }
    }

    for (pid, b) in out.iter_mut() {
        let p = &m.pays[pid];
        // Politiques, decisions, ambition, projets, resolutions.
        let mo = crate::strategie::mods(m, p);
        let fm = crate::strategie::Mods::f;

        // ── Electricite ──
        let (mut ep, mut ec) = (0.0, 0.0);
        let thermique_ok = p.res[ME] > 1.0;
        let nucleaire_ok = p.ur_enrichi > 0.5;
        for (id, n) in &b.niv {
            let Some(d) = bat(id) else { continue };
            let n = *n as f64;
            if d.elec > 0.0 {
                let actif = match id.as_str() {
                    "centrale_thermique" => thermique_ok,
                    "centrale_nucleaire" => nucleaire_ok,
                    _ => true,
                };
                if actif {
                    ep += d.elec * n;
                }
            } else {
                ec += -d.elec * n;
            }
        }
        if p.spe == "energetique" { ep *= 1.30; }
        ep += fab::effet(&p.stock, "electricite");
        let ratio = if ec > 0.0 { (ep / ec).min(1.0) } else { 1.0 };
        b.elec_prod = ep;
        b.elec_cons = ec;
        b.elec_ratio = ratio;

        let spe = p.spe.as_str();

        // ── Main-d'oeuvre : chaque niveau de batiment (sauf les villes)
        // emploie des ouvriers, pris parmi les actifs qui ne sont pas soldats.
        let (sold, recr) = demo::soldats(m, *pid);
        b.enfants = demo::entre(p, 0, demo::AGE_ACTIF);
        b.actifs = demo::entre(p, demo::AGE_ACTIF, demo::AGE_RETRAITE);
        b.retraites = demo::entre(p, demo::AGE_RETRAITE, demo::NB_AGES);
        b.soldats = sold;
        b.recrues = recr;
        // Robotisation : 20 % d'ouvriers en moins par batiment.
        let robots = if p.a("ind_robotisation") { 0.8 } else { 1.0 };
        b.emplois = b.niv.iter().filter(|(k, _)| k.as_str() != "ville").map(|(_, &n)| n as f64).sum::<f64>() * demo::EMPLOIS_PAR_NIVEAU * robots;
        // TVA : au-dela de 20 %, une partie des actifs ne veut plus
        // travailler (le salaire net ne vaut plus la peine).
        b.tva = p.tva.clamp(0.0, demo::TVA_MAX);
        b.greve = crate::opinion::greve(p.opinion);
        b.participation = demo::participation(b.tva) * (1.0 - 0.5 * b.greve);
        let civils = (b.actifs - sold - recr).max(0.0);
        let dispo = civils * b.participation;
        b.travailleurs = dispo.min(b.emplois);
        // Les autres travaillent dans les commerces et services (8 % de
        // chomage frictionnel).
        b.prive = (dispo - b.travailleurs) * 0.92;
        b.chomeurs = (civils - b.travailleurs - b.prive).max(0.0);
        b.chomage = if civils > 0.0 { b.chomeurs / civils } else { 0.0 };
        b.travail = if b.emplois > 0.0 { (dispo / b.emplois).min(1.0) } else { 1.0 };
        // Activite taxable : services (1 credit/min pour 1000 employes,
        // +5 % par niveau de centre commercial), industrie (2), et les
        // centres commerciaux eux-memes.
        let cc = b.n("centre_commercial") * if p.a("eco_distribution") { 1.5 } else { 1.0 };
        b.activite = b.prive / 1000.0 * (1.0 + (0.05 * cc).min(1.0)) + b.travailleurs / 1000.0 * 2.0 + 12.0 * cc * b.travail;
        if p.a("eco_fiscalite") {
            b.activite *= 1.1;
        }
        b.recettes_tva = b.activite * b.tva;
        b.duree_formation = demo::duree_formation(b) * if p.a("mil_conscription") { 0.6 } else { 1.0 };
        let mut rel: Vec<(u8, f64)> = religions.remove(pid).unwrap_or_default().into_iter().filter(|(r, h)| *r > 0 && *h > 0.0).collect();
        rel.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        b.religions = rel;
        // Sans ouvriers, les batiments tournent au ralenti (comme sans courant).
        let ratio = ratio * b.travail;

        // ── Population : capacite d'accueil des terres + logements ──
        let urbanisme = 1.0 + 0.06 * p.niv("urbanisme");
        b.pop_cap = accueil.get(pid).copied().unwrap_or(0.0) * 1.3 / 1000.0
            + (200.0 * b.n("capitale") + 140.0 * b.n("ville") * urbanisme + 30.0 * b.n("hopital")) * (1.0 + 0.05 * p.niv("agronomie"));
        b.croissance = 1.0
            + 0.15 * b.n("hopital") * ratio
            + if p.a("eco_etat_providence") { 0.2 } else { 0.0 }
            + if spe == "agricole" { 0.4 } else { 0.0 }
            + fab::effet(&p.stock, "croissance")
            + mo.croissance;
        b.croissance = b.croissance.max(0.2);

        // ── Production (par minute) ──
        // Le territoire rapporte aussi : 0,15 credit par minute et par case.
        // Le petrole des puits est vendu : +25 credits par minute et par niveau.
        let mut cr = 40.0 * b.n("capitale") + 6.0 * b.n("ville") * ratio + 3.0 * b.n("usine") * ratio + b.recettes_tva + 0.15 * b.cases as f64 / (b.echelle * b.echelle)
            + 25.0 * b.n("puits_petrole") * ratio;
        let mut mult_cr = 1.0 + if p.a("eco_banque") { 0.08 } else { 0.0 };
        mult_cr += 0.05 * p.niv("fiscalite");
        if p.a("eco_etat_providence") { mult_cr += 0.10; }
        if spe == "commerciale" { mult_cr += 0.15; }
        mult_cr += fab::effet(&p.stock, "credits");
        // Batiments relies par la route ou le rail.
        let reseau = 1.0 + p.reseau.bonus;
        cr *= mult_cr * fm(mo.credits) * reseau;

        // Plus de nourriture dans le jeu (case gardee pour les numeros).
        let no = 0.0;

        let extraction = if p.a("ind_extraction") { 1.25 } else { 1.0 };
        let car = b.carrieres;
        // Production par minute et par niveau (relevee le 2026-10-05).
        let me = (15.0 * b.n("capitale") + (25.0 * b.n("mine") + 10.0 * car[0]) * ratio) * extraction;
        let le = (2.0 * b.n("foreuse") + 1.0 * car[3]) * ratio;
        let ur = (8.0 * b.n("mine_uranium") + 4.0 * car[2]) * ratio;
        let tr = (8.0 * b.n("extracteur_tr") + 4.0 * car[1]) * ratio;
        let mine = if spe == "miniere" { 1.20 } else { 1.0 } * fm(mo.minerais) * reseau;
        b.prod = [cr, no, me * mine, le * mine, ur * mine, tr * mine];

        // ── Consommation ──
        let mut conso = [0.0; NB_RES];
        if thermique_ok { conso[ME] += 3.0 * b.n("centrale_thermique") * if spe == "energetique" { 0.75 } else { 1.0 }; }
        let logistique = (1.0 - 0.04 * p.niv("logistique")) * fm(mo.entretien);
        for (t, n) in &b.unites {
            if let Some(u) = unite(t) {
                let n = *n as f64;
                conso[CR] += u.entretien[0] * n * logistique;
                conso[CR] += u.entretien[2] * 6.0 * n * logistique;
                b.puissance += u.puissance * n;
            }
        }
        b.conso = conso;

        // ── Recherche / influence ──
        let mut rech = 12.0 * b.n("capitale") + (15.0 * b.n("laboratoire") + 90.0 * b.n("labo_quantique")) * ratio + 0.22 * p.pop.max(0.0).sqrt();
        if p.a("ind_electronique") { rech *= 1.10; }
        if spe == "scientifique" { rech *= 1.20; }
        rech *= 1.0 + 0.08 * p.niv("sciences");
        b.recherche = rech * fm(mo.recherche);

        // Rare : ce qu'on en fait (politiques, votes, embargos) est un choix.
        let mut infl = 0.06 + 0.1 * b.n("capitale") + 0.3 * (b.n("ambassade") * ratio).powf(0.8);
        if p.a("dip_traites") { infl += 0.15; }
        if p.a("dip_onu") { infl += 0.5; }
        let mut mult_i = 1.0;
        mult_i += 0.06 * p.niv("rayonnement");
        if spe == "diplomatique" { mult_i += 0.30; }
        b.influence = infl * mult_i * fm(mo.influence);

        // ── Capacites ──
        b.stock = (3000.0 + 4000.0 * b.n("entrepot")) * (1.0 + 0.12 * p.niv("stockage"));
        let mut cap = 10.0 + 6.0 * b.n("capitale") + 2.0 * b.n("ville");
        cap += 2.0 * p.niv("administration");
        if p.a("dip_onu") { cap += 10.0; }
        if spe == "diplomatique" { cap += 4.0; }
        if spe == "batisseuse" { cap += 3.0; }
        b.capacite = cap as u32;

        let mut v = 1.0 + 0.12 * b.n("usine") * ratio;
        v += 0.06 * p.niv("productivite");
        if spe == "industrielle" { v += 0.15; }
        v += fab::effet(&p.stock, "construction");
        b.vitesse = v * fm(mo.vitesse);
        b.slots = (2 + (b.n("usine") as usize) / 3).min(5);
        b.troupes_max = (front::maximum(p, b) * fm(mo.troupes)).round();
        let f = crate::armee::forces(m, *pid);
        b.mult_attaque = f.attaque;
        b.mult_defense = f.defense;
        b.equipage = f.equipage;
        b.equipe = f.equipe;
        b.mods = mo;
    }
    crate::diplomatie::commerce(m, &mut out);
    crate::vassaux::tributs(m, &mut out);
    out
}

// ══════════════════════════════════════════════════════════════════
// Couts
// ══════════════════════════════════════════════════════════════════
pub fn niveau_max(p: &Pays) -> u8 {
    if p.a("ind_grands_travaux") { 8 } else { 5 }
}

/// Prix d'un batiment : il monte avec le nombre de niveaux du meme type deja
/// possedes (+6 % chacun au-dela de 3), pour qu'il faille varier et choisir.
pub fn cout_batiment(p: &Pays, d: &BatDef, niv: u8) -> Res {
    let n = p.nb_bat.get(d.id).copied().unwrap_or(0) + p.chantiers.iter().filter(|c| c.bat == d.id).count() as u32;
    let k = 1.06f64.powi(n.saturating_sub(3).min(150) as i32);
    let mut c = cout_base(p, d, niv);
    c[CR] = (c[CR] * k).round();
    c[ME] = (c[ME] * k.sqrt()).round();
    c
}

/// Prix sans la hausse due au nombre (sert aussi aux remboursements).
pub fn cout_base(p: &Pays, d: &BatDef, niv: u8) -> Res {
    let f = 1.7f64.powi(niv as i32 - 1);
    let mut c = d.cout.map(|v| (v * f).round());
    c[ME] = (c[ME] * (1.0 - 0.03 * p.niv("siderurgie"))).round();
    if p.spe == "industrielle" { c[ME] = (c[ME] * 0.9).round(); }
    if p.spe == "forteresse" && d.id == "fort" { c = c.map(|v| (v * 0.7).round()); }
    c
}

pub fn temps_batiment(d: &BatDef, niv: u8) -> f64 {
    d.temps * 1.45f64.powi(niv as i32 - 1)
}

pub fn cout_unite(p: &Pays, u: &UniteDef, qte: u32) -> Res {
    let mut c = u.cout.map(|v| v * qte as f64);
    c[ME] *= 1.0 - 0.03 * p.niv("siderurgie");
    if p.spe == "militaire" { c = c.map(|v| v * 0.85); }
    c.map(|v| v.round())
}

/// Cout (points) de la prochaine recherche `id` : une technologie, ou
/// « am:<id> » pour le niveau suivant d'une amelioration. None si deja
/// acquise, au niveau maximal ou inconnue.
pub fn cout_recherche(p: &Pays, id: &str) -> Option<f64> {
    match id.strip_prefix("am:") {
        Some(a) => {
            let d = amelioration(a)?;
            let n = p.niv(a);
            (n < d.max as f64).then(|| cout_amelio(d, n))
        }
        None => {
            let d = tech(id)?;
            (!p.a(id)).then_some(cout_tech(d))
        }
    }
}

pub fn nom_recherche(id: &str) -> Option<String> {
    match id.strip_prefix("am:") {
        Some(a) => amelioration(a).map(|d| d.nom.to_string()),
        None => tech(id).map(|d| d.nom.to_string()),
    }
}

/// La derniere technologie : elle exige tout l'arbre, et au moins
/// DUREE_FINALE secondes reelles de recherche (des semaines de jeu).
pub const TECH_FINALE: &str = "mil_nucleaire";
pub const DUREE_FINALE: i64 = 14 * 86_400;
/// Armes qu'on ne fabrique et ne tire qu'avec la technologie finale.
pub const ARMES_ULTIMES: &[&str] = &["ogive_nucleaire", "ogive_h", "bombe_antimatiere", "bombe_trou_noir", "generateur_point_zero"];

/// Technologies qui manquent encore pour lancer la technologie finale.
pub fn manque_finale(p: &Pays) -> Vec<&'static str> {
    TECHS.iter().filter(|t| t.id != TECH_FINALE && !p.a(t.id)).map(|t| t.nom).collect()
}

/// Prix (credits) d'un point de recherche et d'un point d'influence au marche.
pub const PRIX_POINT_RECHERCHE: f64 = 12.0;
/// L'influence sert aux politiques, au Conseil et aux embargos : l'acheter
/// coute cher, sinon la diplomatie ne vaut plus rien.
pub const PRIX_INFLUENCE: f64 = 150.0;

/// Prix d'une unite achetee toute faite au marche : son cout converti en
/// credits aux prix du jour, x1,5 (x2,5 sans la technologie).
pub fn prix_unite_marche(p: &Pays, u: &UniteDef, prix: &Res) -> f64 {
    let c = cout_unite(p, u, 1);
    let valeur: f64 = (0..NB_RES).map(|i| if i == CR { c[i] } else { c[i] * prix[i] }).sum();
    let marge = if u.tech.is_empty() || p.a(u.tech) { 1.5 } else { 2.5 };
    (valeur * marge).ceil()
}

/// Puissance d'une charge nucleaire, en « kg d'uranium enrichi » :
/// plutonium x1,5 (+30 % au plus avec le double d'explosifs), ogive
/// nucleaire 90 par ogive, bombe H 2 000 par bombe.
pub fn puissance_nucleaire(fissile: &str, quantite: f64, explosifs: f64) -> f64 {
    match fissile {
        "ogive" => quantite * 90.0,
        "ogive_h" => quantite * 2000.0,
        _ => {
            let mini = explosifs_requis(quantite);
            let bonus = if explosifs > 0.0 { ((explosifs / mini) - 1.0).clamp(0.0, 1.0) * 0.3 } else { 0.0 };
            quantite * if fissile == "plutonium" { 1.5 } else { 1.0 } * (1.0 + bonus)
        }
    }
}

/// Rayon (cases) d'une frappe : 5 kg de plutonium = 20 cases ; le rayon
/// grandit comme la racine carree de la puissance.
pub fn rayon_nucleaire(rend: f64) -> i64 {
    let facteur = 19.0 / (5.0f64 * 1.5).sqrt();
    (1.0 + facteur * rend.max(0.0).sqrt()).floor() as i64
}

fn charge_texte(fissile: &str, q: f64) -> String {
    match fissile {
        "ogive" => format!("{} ogive(s) nucléaire(s)", q),
        "ogive_h" => format!("{} bombe(s) H", q),
        "plutonium" => format!("{} kg de plutonium", q.round()),
        _ => format!("{} kg d'uranium", q.round()),
    }
}

/// Explosifs minimum pour faire detoner `kg` de matiere fissile.
pub fn explosifs_requis(kg: f64) -> f64 {
    (5.0 + kg / 4.0).ceil()
}

/// Risque d'accident a la mise en service d'une centrale nucleaire sans
/// la technologie « Nucleaire civil ».
pub const RISQUE_ACCIDENT: f64 = 0.25;

/// Accident nucleaire : la centrale est detruite, la zone irradiee, la
/// population touchee, et un nuage radioactif part avec le vent.
fn accident_nucleaire(m: &mut Monde, pid: u32, i: usize, rng: &mut impl Rng) {
    m.cases[i].bat = None;
    m.cases[i].niv = 0;
    for v in m.rayon(i, 1) {
        m.cases[v].irradiee = (m.temps + 900.0) as f32;
        m.toucher(v);
    }
    if let Some(p) = m.pays.get_mut(&pid) {
        p.pop *= 0.85;
    }
    let id = m.nouvel_id();
    m.nuages.push(Nuage { id, case: i, dir: rng.gen_range(0..6), reste: 360.0, pas: 15.0 });
    m.effets.push(Effet { genre: "nucleaire".into(), case: i, rayon: 0 });
    let nom = m.nom_pays(pid);
    m.evenement(None, "nucleaire", format!("Accident nucléaire en {} : une centrale a explosé, un nuage radioactif dérive.", nom), Some(i));
}

/// Vitesse de croissance d'un trou noir : 1 case de rayon toutes les 5 min
/// de jeu. Il ne s'arrete qu'apres avoir couvert toute la carte.
pub const CROISSANCE_TROU_NOIR: f64 = 1.0 / 300.0;

/// Les trous noirs grossissent ; a chaque case de rayon gagnee, ils avalent
/// tout (terres, meme celles du tireur, batiments, armees) et laissent une
/// zone morte.
fn trous_noirs(m: &mut Monde, dt: f64) {
    let max = m.largeur.max(m.hauteur) as f64;
    for k in 0..m.trous_noirs.len() {
        let t = &mut m.trous_noirs[k];
        let avant = (t.rayon + 1e-9).floor() as i64;
        t.rayon = (t.rayon + dt * CROISSANCE_TROU_NOIR).min(max);
        let apres = (t.rayon + 1e-9).floor() as i64;
        if apres <= avant {
            continue;
        }
        let (centre, r) = (t.case, apres);
        avaler(m, centre, r);
        m.evenement(None, "nucleaire", format!("Le trou noir grossit : il avale tout dans un rayon de {} cases.", r), Some(centre));
    }
}

/// Zone morte autour d'un trou noir : le disque d'accretion detruit la
/// carte elle-meme (neant), plus personne, plus rien.
fn avaler(m: &mut Monde, centre: usize, r: i64) {
    for v in m.rayon(centre, r) {
        m.armees.retain(|_, a| a.case != v);
        let c = &mut m.cases[v];
        let ancien = c.proprio.take();
        let deja = c.terrain == T_NEANT && ancien.is_none() && c.bat.is_none() && (c.irradiee as f64) > m.temps;
        c.bat = None;
        c.niv = 0;
        c.terrain = T_NEANT;
        c.depot = D_AUCUN;
        c.irradiee = (m.temps + 3600.0) as f32;
        if let Some(o) = ancien {
            if let Some(p) = m.pays.get_mut(&o) {
                p.chantiers.retain(|x| x.case != v);
                p.productions.retain(|x| x.case != v);
            }
        }
        if !deja {
            m.toucher(v);
        }
    }
    let sans_capitale: Vec<u32> = m.pays.values().filter(|p| !p.elimine && m.cases[p.capitale].proprio != Some(p.id)).map(|p| p.id).collect();
    for o in sans_capitale {
        relocaliser_capitale(m, o);
    }
}

/// Les nuages avancent avec le vent (qui tourne un peu) et irradient
/// les cases qu'ils survolent.
fn nuages(m: &mut Monde, dt: f64, rng: &mut impl Rng) {
    let mut garder = Vec::new();
    for mut n in std::mem::take(&mut m.nuages) {
        n.reste -= dt;
        n.pas -= dt;
        if n.pas <= 0.0 {
            n.pas += 15.0;
            if rng.gen_bool(0.3) {
                n.dir = (n.dir + if rng.gen_bool(0.5) { 1 } else { 5 }) % 6;
            }
            let voisins = m.voisins(n.case);
            match voisins.get(n.dir % voisins.len().max(1)) {
                Some(&v) => n.case = v,
                None => n.reste = 0.0,
            }
            m.cases[n.case].irradiee = m.cases[n.case].irradiee.max((m.temps + 240.0) as f32);
            m.toucher(n.case);
        }
        if n.reste > 0.0 {
            garder.push(n);
        }
    }
    m.nuages = garder;
}

/// Anciennes sauvegardes : les technologies-bonus supprimees deviennent
/// des niveaux d'amelioration equivalents ; les ids inconnus sont retires.
pub fn migrer(m: &mut Monde) {
    const CORRESPONDANCES: &[(&str, &str, u8)] = &[
        ("mil_doctrine", "armement", 2), ("eco_fiscalite", "fiscalite", 2), ("eco_bourse", "fiscalite", 3),
        ("eco_agriculture", "agronomie", 3), ("eco_urbanisme", "urbanisme", 4), ("eco_logistique", "logistique", 5),
        ("dip_administration", "administration", 2), ("dip_propagande", "rayonnement", 2), ("dip_soft_power", "rayonnement", 3),
        ("ind_mecanique", "productivite", 2), ("ind_automatisation", "productivite", 4), ("ind_acier", "siderurgie", 5),
        ("ind_stockage", "stockage", 4), ("ind_robotique", "robotique", 5),
    ];
    for p in m.pays.values_mut() {
        for &(ancienne, am, niv) in CORRESPONDANCES {
            if p.a(ancienne) {
                let max = amelioration(am).map(|d| d.max).unwrap_or(10);
                let n = p.amelio.entry(am.to_string()).or_insert(0);
                *n = (*n + niv).min(max);
            }
        }
        p.techs.retain(|t| tech(t).is_some());
        let valide = |x: &String| cout_recherche_valide(x);
        p.file_recherche.retain(valide);
        if p.recherche.as_ref().map(|r| !cout_recherche_valide(r)).unwrap_or(false) {
            p.recherche_stock += p.recherche_prog;
            p.recherche_prog = 0.0;
            p.recherche = None;
        }
    }
    // Annexions des anciennes parties (systeme des commandants, retire).
    for p in m.pays.values_mut() {
        p.chantiers.retain(|c| c.bat != "annexion");
    }
    // Version 2 : plus de petrole, les minerais deviennent les ressources de
    // base. L'ancien petrole compte comme minerai commun, les minerais du
    // stock passent dans les ressources, les gisements de petrole deviennent
    // des filons de minerai commun.
    if m.version < 2 {
        m.prix[LE] = 0.0;
        for p in m.pays.values_mut() {
            p.res[ME] += p.res[LE];
            p.res[LE] = 0.0;
            for (id, i) in [("minerai_commun", ME), ("minerai_legendaire", LE), ("minerai_radioactif", UR), ("minerai_rare", TR)] {
                p.res[i] += p.stock.remove(id).unwrap_or(0.0);
            }
            p.fabrications.retain(|f| !f.objet.starts_with("res:"));
        }
        for c in m.cases.iter_mut() {
            if c.depot == D_PETROLE {
                c.depot = D_METAL;
            }
        }
        m.version = 2;
    }
    // Version 3 : plus de nourriture.
    if m.version < 3 {
        m.prix[NO] = 0.0;
        for p in m.pays.values_mut() {
            p.res[NO] = 0.0;
        }
        m.version = 3;
    }
    // Version 8 : une seule armee. Les unites des armees et des escadres
    // en vol rejoignent le materiel national.
    if m.version < 8 {
        let armees: Vec<Armee> = std::mem::take(&mut m.armees).into_values().collect();
        let missions: Vec<Mission> = std::mem::take(&mut m.missions).into_values().collect();
        for (pid, lot) in armees.iter().map(|a| (a.proprio, &a.unites)).chain(missions.iter().map(|x| (x.proprio, &x.unites))) {
            if let Some(p) = m.pays.get_mut(&pid) {
                crate::armee::ajouter(p, lot);
            }
        }
    }
    // Version 7 : la capitale est l'unique centre administratif (les anciens
    // deviennent des commissariats), la place financiere devient un centre
    // commercial (la TVA remplace son bonus).
    if m.version < 7 {
        for i in 0..m.cases.len() {
            let nouveau = match m.cases[i].bat.as_deref() {
                Some("centre_admin") => "commissariat",
                Some("banque") => "centre_commercial",
                _ => continue,
            };
            m.cases[i].bat = Some(nouveau.into());
            m.toucher(i);
        }
        for p in m.pays.values_mut() {
            p.chantiers.retain(|c| c.bat != "centre_admin" && c.bat != "banque");
        }
    }
    // Version 6 : plus de fermes, d'anciennes fabriques ni de sols fertiles.
    if m.version < 6 {
        for i in 0..m.cases.len() {
            let c = &mut m.cases[i];
            let mut change = false;
            match c.bat.as_deref() {
                Some("ferme") => { c.bat = None; c.niv = 0; change = true; }
                Some("fabrique") => { c.bat = Some("usine".into()); change = true; }
                _ => {}
            }
            if c.depot == D_FERTILE {
                c.depot = D_AUCUN;
            }
            if change {
                m.toucher(i);
            }
        }
        for p in m.pays.values_mut() {
            p.chantiers.retain(|c| c.bat != "ferme" && c.bat != "fabrique");
        }
    }
    // Version 4 : duree des lots en qte^0,75 (avant : proportionnelle).
    if m.version < 4 {
        for p in m.pays.values_mut() {
            for f in p.fabrications.iter_mut() {
                let q = f.qte.max(1) as f64;
                let nouveau = f.total / q * q.powf(0.75);
                let fait = if f.total > 0.0 { 1.0 - f.reste / f.total } else { 0.0 };
                f.total = nouveau;
                f.reste = nouveau * (1.0 - fait);
            }
        }
        m.version = 4;
    }
    // Version 9 : la protection des nouveaux passe a 7 jours. Ceux qui sont
    // arrives cette semaine et n'ont attaque personne en profitent aussi.
    if m.version < 9 {
        let paisibles: Vec<u32> = m.pays.keys().copied().filter(|&a| !m.pays.keys().any(|&b| m.en_guerre(a, b))).collect();
        for id in paisibles {
            let p = m.pays.get_mut(&id).unwrap();
            if p.protection > 0 {
                p.protection = p.protection.max(p.cree + 7 * 86_400);
            }
        }
    }
    m.version = m.version.max(9);
}

fn cout_recherche_valide(id: &String) -> bool {
    match id.strip_prefix("am:") {
        Some(a) => amelioration(a).is_some(),
        None => tech(id).is_some(),
    }
}

/// Volatilite des prix (ecart type relatif par racine de seconde) et
/// probabilite par seconde d'un choc sur une ressource donnee.
const VOLATILITE: f64 = 0.012;
const CHOC_PAR_S: f64 = 0.0002;

fn marche(m: &mut Monde, dt: f64, rng: &mut impl Rng) {
    for c in m.cours.values_mut() {
        *c += (1.0 - *c) * (0.003 * dt).min(1.0);
    }
    m.cours.retain(|_, c| (*c - 1.0).abs() > 0.005);
    // La case 1 (nourriture) n'existe plus dans le jeu.
    for i in 2..NB_RES {
        let base = RESSOURCES[i].prix_base;
        // Bruit gaussien (Box-Muller)
        let (u1, u2): (f64, f64) = (rng.gen_range(1e-9..1.0), rng.gen());
        let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
        m.prix[i] *= (z * VOLATILITE * dt.sqrt()).exp();
        m.prix[i] += (base - m.prix[i]) * (0.004 * dt).min(1.0);
        if rng.gen_bool((CHOC_PAR_S * dt).min(1.0)) {
            let hausse = rng.gen_bool(0.5);
            let ampleur = rng.gen_range(0.15..0.45);
            m.prix[i] *= if hausse { 1.0 + ampleur } else { 1.0 - ampleur * 0.7 };
            let nom = RESSOURCES[i].nom.to_lowercase();
            let pct = (ampleur * if hausse { 100.0 } else { 70.0 }).round();
            let texte = if hausse {
                format!("Marché : pénurie de {}, le prix bondit de {} %.", nom, pct)
            } else {
                format!("Marché : surproduction de {}, le prix chute de {} %.", nom, pct)
            };
            m.evenement(None, "monde", texte, None);
        }
        m.prix[i] = m.prix[i].clamp(base * 0.25, base * 4.0);
    }
}

/// Terres neutres encerclees par UNE nation (la mer et le bord du monde
/// ferment aussi la poche) : elles lui reviennent, sauf si des troupes
/// etrangeres s'y trouvent ou si une autre nation touche la poche.
/// Garde-fou : taille maximale (provinces) d'une poche prise par encerclement.
const POCHE_MAX: usize = 400;

pub fn encerclements(m: &mut Monde) {
    let n = m.cases.len();
    // Numero du parcours qui a visite chaque case (0 = aucun). Une poche ne
    // peut toucher que la nation qui l'entoure : on ne part que des cases
    // neutres voisines d'un territoire (la carte compte des millions de
    // cases, surtout de la terre neutre).
    let mut vu = vec![0u32; n];
    let mut departs: Vec<usize> = Vec::new();
    for (i, c) in m.cases.iter().enumerate() {
        if c.proprio.is_some() {
            for v in m.voisins(i) {
                if m.cases[v].proprio.is_none() && est_terre(m.cases[v].terrain) {
                    departs.push(v);
                }
            }
        }
    }
    let mut numero = 0u32;
    for depart in departs {
        if vu[depart] != 0 {
            continue;
        }
        numero += 1;
        let mut poche = vec![depart];
        let mut pile = vec![depart];
        vu[depart] = numero;
        let mut entoure_par: Option<u32> = None;
        let mut ouverte = false;
        let mut cote = false;
        let mut contact: HashSet<usize> = HashSet::new();
        let mut trop = false;
        while let Some(i) = pile.pop() {
            // Une poche plus grande que POCHE_MAX n'est pas une poche : on
            // arrete tot (la carte compte des millions de cases).
            if poche.len() > POCHE_MAX {
                trop = true;
                break;
            }
            let voisins = m.voisins(i);
            if voisins.len() < 6 {
                cote = true; // bord du monde : ferme la poche comme la mer
            }
            for v in voisins {
                let c = &m.cases[v];
                if !est_terre(c.terrain) {
                    cote = true;
                } else if let Some(o) = c.proprio {
                    contact.insert(v);
                    match entoure_par {
                        None => entoure_par = Some(o),
                        Some(x) if x != o => ouverte = true,
                        _ => {}
                    }
                } else if vu[v] == 0 {
                    vu[v] = numero;
                    poche.push(v);
                    pile.push(v);
                } else if vu[v] != numero {
                    // Relie a une zone deja parcourue (trop grande, ou
                    // ouverte) : ce n'est pas une poche fermee.
                    ouverte = true;
                }
            }
        }
        if trop {
            continue;
        }
        let Some(pid) = entoure_par else { continue };
        // Garde-fou, et contre la mer : une poche adossée à l'eau doit être
        // bien bordée par la nation (sinon un seul point sur la côte d'une
        // île donnerait toute l'île).
        if poche.len() > POCHE_MAX || (cote && contact.len() < (poche.len() / 4).max(2)) {
            continue;
        }
        if ouverte || m.pays.get(&pid).map(|p| p.elimine).unwrap_or(true) {
            continue;
        }
        let etrangers = m.armees.values().any(|a| a.proprio != pid && poche.contains(&a.case));
        if etrangers {
            continue;
        }
        for &i in &poche {
            m.cases[i].proprio = Some(pid);
            m.toucher(i);
            for p in m.pays.values_mut() {
                p.chantiers.retain(|c| !(c.case == i && c.bat == "annexion"));
            }
        }
        let texte = if poche.len() == 1 {
            "Territoire encerclé : une province rejoint votre nation.".to_string()
        } else {
            format!("Territoire encerclé : {} provinces rejoignent votre nation.", poche.len())
        };
        m.evenement(Some(pid), "construction", texte, Some(poche[0]));
    }
}

pub fn frais_marche(p: &Pays) -> f64 {
    if p.a("eco_mondialisation") {
        0.0
    } else if p.a("eco_commerce") || p.spe == "commerciale" {
        0.04
    } else {
        0.08
    }
}

fn peut_payer(p: &Pays, c: &Res) -> bool {
    (0..NB_RES).all(|i| p.res[i] + 1e-9 >= c[i])
}

fn payer(p: &mut Pays, c: &Res) {
    for i in 0..NB_RES {
        p.res[i] -= c[i];
    }
}

fn rembourser(p: &mut Pays, c: &Res, part: f64) {
    for i in 0..NB_RES {
        p.res[i] += c[i] * part;
    }
}

fn manque(c: &Res, p: &Pays) -> String {
    let v: Vec<String> = (0..NB_RES)
        .filter(|&i| p.res[i] + 1e-9 < c[i])
        .map(|i| format!("{} {}", (c[i] - p.res[i]).ceil(), RESSOURCES[i].nom.to_lowercase()))
        .collect();
    format!("Ressources insuffisantes : il manque {}.", v.join(", "))
}

fn mod_attaque(p: &Pays, u: &UniteDef) -> f64 {
    let mut m = 1.0;
    if u.domaine == DOM_TERRE { m += 0.05 * p.niv("armement"); }
    if p.spe == "militaire" { m += 0.10; }
    m
}

// ══════════════════════════════════════════════════════════════════
// Armees : helpers
// ══════════════════════════════════════════════════════════════════
pub fn domaine(a: &Armee) -> &'static str {
    a.unites.keys().next().and_then(|t| unite(t)).map(|u| u.domaine).unwrap_or(DOM_TERRE)
}

fn domaine_unites(u: &BTreeMap<String, u32>) -> &'static str {
    u.keys().next().and_then(|t| unite(t)).map(|u| u.domaine).unwrap_or(DOM_TERRE)
}

pub fn vitesse_armee(a: &Armee) -> f64 {
    a.unites
        .keys()
        .filter_map(|t| unite(t))
        .map(|u| u.vitesse)
        .fold(f64::MAX, f64::min)
        .min(50.0)
}

fn total_unites(u: &BTreeMap<String, u32>) -> u32 {
    u.values().sum()
}

fn hostile(m: &Monde, a: u32, b: u32) -> bool {
    m.en_guerre(a, b)
}

fn peut_traverser(m: &Monde, pid: u32, i: usize) -> bool {
    match m.cases[i].proprio {
        None => true,
        Some(o) => o == pid || m.meme_bloc(pid, o) || m.en_guerre(pid, o),
    }
}

fn a_port(m: &Monde, pid: u32) -> bool {
    m.cases.iter().any(|c| c.proprio == Some(pid) && c.bat.as_deref() == Some("port"))
}

#[derive(PartialEq)]
struct Noeud {
    f: f64,
    i: usize,
}
impl Eq for Noeud {}
impl PartialOrd for Noeud {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Noeud {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.partial_cmp(&self.f).unwrap_or(Ordering::Equal)
    }
}

/// Cout de traversee d'une case pour une armee (None = infranchissable).
fn cout_case(m: &Monde, pid: u32, dom: &str, amphibie: bool, i: usize) -> Option<f64> {
    let c = &m.cases[i];
    let terre = est_terre(c.terrain);
    match dom {
        DOM_TERRE => {
            if terre {
                if !peut_traverser(m, pid, i) {
                    return None;
                }
                let mut k = TERRAINS[c.terrain as usize].cout_mvt;
                if c.bat.as_deref() == Some("fort") && c.proprio.map(|o| o != pid).unwrap_or(false) {
                    k *= 1.0 + 0.2 * c.niv as f64;
                }
                Some(k)
            } else if amphibie {
                Some(2.0)
            } else {
                None
            }
        }
        DOM_MER => {
            if c.terrain == T_NEANT {
                None
            } else if !terre {
                Some(1.0)
            } else if c.bat.as_deref() == Some("port")
                && c.proprio.map(|o| o == pid || m.meme_bloc(pid, o) || m.en_guerre(pid, o)).unwrap_or(false)
            {
                Some(1.0)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn chemin(m: &Monde, pid: u32, depart: usize, cible: usize, dom: &str) -> Option<Vec<usize>> {
    if depart == cible {
        return Some(vec![]);
    }
    let amphibie = dom == DOM_TERRE
        && m.pays.get(&pid).map(|p| p.a("mil_amphibie")).unwrap_or(false)
        && a_port(m, pid);
    cout_case(m, pid, dom, amphibie, cible)?;

    let mut ouvert = BinaryHeap::new();
    let mut g: HashMap<usize, f64> = HashMap::new();
    let mut venu: HashMap<usize, usize> = HashMap::new();
    g.insert(depart, 0.0);
    ouvert.push(Noeud { f: m.distance(depart, cible) as f64, i: depart });
    let mut explores = 0;
    while let Some(Noeud { i, .. }) = ouvert.pop() {
        if i == cible {
            let mut v = vec![i];
            let mut c = i;
            while let Some(&p) = venu.get(&c) {
                if p == depart {
                    break;
                }
                v.push(p);
                c = p;
            }
            v.reverse();
            return Some(v);
        }
        explores += 1;
        if explores > 25_000 {
            return None;
        }
        let gi = g[&i];
        for v in m.voisins(i) {
            let Some(k) = cout_case(m, pid, dom, amphibie, v) else { continue };
            let ng = gi + k;
            if ng < *g.get(&v).unwrap_or(&f64::MAX) {
                g.insert(v, ng);
                venu.insert(v, i);
                ouvert.push(Noeud { f: ng + m.distance(v, cible) as f64, i: v });
            }
        }
    }
    None
}

/// Ajoute des unites a la garnison du bon domaine sur la case (ou en cree une).
/// Materiel livre a une nation : il rejoint le stock national (une seule
/// armee : les soldats et leur materiel, voir armee.rs).
fn deposer_unites(m: &mut Monde, pid: u32, case: usize, unites: &BTreeMap<String, u32>) {
    let _ = case;
    if let Some(p) = m.pays.get_mut(&pid) {
        crate::armee::ajouter(p, unites);
    }
}

/// Ancien systeme d'armees sur la carte (plus utilise).
#[allow(dead_code)]
fn deposer_armee(m: &mut Monde, pid: u32, case: usize, unites: &BTreeMap<String, u32>) {
    let dom = domaine_unites(unites);
    let existante = m
        .armees
        .values()
        .find(|a| a.proprio == pid && a.case == case && a.chemin.is_empty() && a.assaut.is_none() && domaine(a) == dom)
        .map(|a| a.id);
    let id = match existante {
        Some(id) => id,
        None => {
            let id = m.nouvel_id();
            let nom = match dom {
                DOM_AIR => format!("Escadre {}", id),
                DOM_MER => format!("Flotte {}", id),
                DOM_MISSILE => format!("Arsenal {}", id),
                _ => format!("{}e division", id),
            };
            m.armees.insert(id, Armee {
                id, proprio: pid, case, unites: BTreeMap::new(), blessures: BTreeMap::new(),
                chemin: vec![], progres: 0.0, bombarde: None, assaut: None, nom,
            });
            id
        }
    };
    let a = m.armees.get_mut(&id).unwrap();
    for (t, n) in unites {
        *a.unites.entry(t.clone()).or_insert(0) += *n;
    }
}

/// Inflige des degats a un ensemble d'unites. Rend (unites tuees, puissance tuee).
fn blesser(unites: &mut BTreeMap<String, u32>, blessures: &mut BTreeMap<String, f64>, dmg: f64) -> (f64, f64) {
    let poids: f64 = unites.iter().map(|(t, n)| *n as f64 * unite(t).map(|u| u.pv).unwrap_or(100.0)).sum();
    if poids <= 0.0 || dmg <= 0.0 {
        return (0.0, 0.0);
    }
    let (mut tues, mut puiss) = (0.0, 0.0);
    for (t, n) in unites.iter_mut() {
        let Some(u) = unite(t) else { continue };
        let part = *n as f64 * u.pv / poids;
        let b = blessures.entry(t.clone()).or_insert(0.0);
        *b += dmg * part;
        let k = ((*b / u.pv).floor() as u32).min(*n);
        *n -= k;
        *b -= k as f64 * u.pv;
        if *n == 0 {
            *b = 0.0;
        }
        tues += k as f64;
        puiss += k as f64 * u.puissance;
    }
    unites.retain(|_, n| *n > 0);
    blessures.retain(|t, _| unites.contains_key(t));
    (tues, puiss)
}

/// Repartit des degats sur plusieurs armees au prorata de leurs PV.
fn blesser_armees(m: &mut Monde, ids: &[u32], dmg: f64) -> (f64, f64) {
    let poids: Vec<(u32, f64)> = ids
        .iter()
        .filter_map(|id| m.armees.get(id))
        .map(|a| (a.id, a.unites.iter().map(|(t, n)| *n as f64 * unite(t).map(|u| u.pv).unwrap_or(100.0)).sum::<f64>()))
        .collect();
    let total: f64 = poids.iter().map(|(_, w)| w).sum();
    if total <= 0.0 {
        return (0.0, 0.0);
    }
    let (mut tues, mut puiss) = (0.0, 0.0);
    for (id, w) in poids {
        if let Some(a) = m.armees.get_mut(&id) {
            let (t, p) = blesser(&mut a.unites, &mut a.blessures, dmg * w / total);
            tues += t;
            puiss += p;
        }
    }
    (tues, puiss)
}

fn composition(m: &Monde, ids: &[u32]) -> (f64, f64, f64, f64) {
    // (poids terre, poids mer, defense moyenne ponderee, poids total)
    let (mut t, mut s, mut d, mut w) = (0.0, 0.0, 0.0, 0.0);
    for id in ids {
        let Some(a) = m.armees.get(id) else { continue };
        for (ty, n) in &a.unites {
            let Some(u) = unite(ty) else { continue };
            let p = *n as f64 * u.pv;
            if u.domaine == DOM_MER { s += p } else { t += p }
            d += u.defense * p;
            w += p;
        }
    }
    (t, s, if w > 0.0 { d / w } else { 0.0 }, w)
}

fn puissance_feu(m: &Monde, ids: &[u32], cible_terre: f64, cible_mer: f64) -> f64 {
    let tot = cible_terre + cible_mer;
    if tot <= 0.0 {
        return 0.0;
    }
    let (ft, fm) = (cible_terre / tot, cible_mer / tot);
    let mut f = 0.0;
    for id in ids {
        let Some(a) = m.armees.get(id) else { continue };
        let Some(p) = m.pays.get(&a.proprio) else { continue };
        for (ty, n) in &a.unites {
            let Some(u) = unite(ty) else { continue };
            f += *n as f64 * (u.att_sol * ft + u.att_mer * fm) * mod_attaque(p, u);
        }
    }
    f
}

fn est_combattante(a: &Armee) -> bool {
    matches!(domaine(a), DOM_TERRE | DOM_MER) && !a.unites.is_empty()
}

// ══════════════════════════════════════════════════════════════════
// Territoire
// ══════════════════════════════════════════════════════════════════
fn relocaliser_capitale(m: &mut Monde, pid: u32) {
    let mut meilleure: Option<(usize, i64)> = None;
    for (i, c) in m.cases.iter().enumerate() {
        if c.proprio != Some(pid) {
            continue;
        }
        let score = match c.bat.as_deref() {
            Some("ville") => 100 + c.niv as i64,
            Some(_) => 10,
            None => 1,
        };
        if meilleure.map(|(_, s)| score > s).unwrap_or(true) {
            meilleure = Some((i, score));
        }
    }
    if let Some((i, _)) = meilleure {
        m.cases[i].bat = Some("capitale".into());
        m.cases[i].niv = 1;
        m.cases[i].degats = 0.0;
        m.toucher(i);
        if let Some(p) = m.pays.get_mut(&pid) {
            p.capitale = i;
        }
        m.evenement(Some(pid), "alerte", "Le gouvernement s'est replié dans une nouvelle capitale.".into(), Some(i));
    }
}

pub fn capturer(m: &mut Monde, pid: u32, i: usize) {
    let ancien = m.cases[i].proprio;
    if ancien == Some(pid) {
        return;
    }
    m.cases[i].proprio = Some(pid);
    let mut capitale_tombee = false;
    if let Some(b) = m.cases[i].bat.clone() {
        if &*b == "capitale" {
            capitale_tombee = true;
            m.cases[i].bat = Some("ville".into());
            m.cases[i].niv = m.cases[i].niv.max(1);
        } else if m.cases[i].niv > 1 {
            m.cases[i].niv -= 1;
        }
    }
    m.cases[i].degats = 0.0;
    m.toucher(i);
    if ancien.is_some() {
        demo::case_conquise(m, pid, i);
    }

    // Garnisons non combattantes (avions au sol, missiles) perdues.
    if let Some(a) = ancien {
        let perdues: Vec<u32> = m
            .armees
            .values()
            .filter(|x| x.proprio == a && x.case == i && !est_combattante(x))
            .map(|x| x.id)
            .collect();
        for id in perdues {
            m.armees.remove(&id);
        }
        if let Some(p) = m.pays.get_mut(&a) {
            p.chantiers.retain(|c| c.case != i);
            p.productions.retain(|c| c.case != i);
        }
    }
    let nom_att = m.nom_pays(pid);
    if let Some(p) = m.pays.get_mut(&pid) {
        p.stats.cases_conquises += 1;
    }
    if let Some(a) = ancien {
        // Bilan de la guerre : qui a pris combien de provinces.
        if let Some(r) = m.relations.get_mut(&Monde::cle_rel(pid, a)) {
            r.prises[(pid > a) as usize] += 1;
        }
        let nom_def = m.nom_pays(a);
        // Sur la carte fine, une offensive prend des dizaines de cases par
        // minute : une annonce toutes les 30 s au plus (la fenetre de
        // bataille montre le reste).
        let maint = maintenant();
        let e = m.annonces_prises.entry((pid, a)).or_insert((0, 0));
        e.1 += 1;
        if maint - e.0 >= 30 {
            let n = e.1;
            *e = (maint, 0);
            if n <= 1 {
                m.evenement(Some(a), "alerte", format!("{} s'est emparé d'une de vos provinces.", nom_att), Some(i));
                m.evenement(Some(pid), "victoire", format!("Province conquise sur {}.", nom_def), Some(i));
            } else {
                m.evenement(Some(a), "alerte", format!("{} s'est emparé de {} de vos provinces.", nom_att, n), Some(i));
                m.evenement(Some(pid), "victoire", format!("{} provinces conquises sur {}.", n, nom_def), Some(i));
            }
        }
        if capitale_tombee {
            let butin = m.pays.get(&a).map(|p| (p.res[CR] * 0.25).floor()).unwrap_or(0.0);
            if let Some(p) = m.pays.get_mut(&a) {
                p.res[CR] -= butin;
            }
            if let Some(p) = m.pays.get_mut(&pid) {
                p.res[CR] += butin;
            }
            m.evenement(None, "guerre", format!("La capitale de {} est tombée aux mains de {} !", nom_def, nom_att), Some(i));
            crate::diplomatie::capitale_prise(m, pid, a);
            relocaliser_capitale(m, a);
        }
    }
}

fn reduire_batiment(m: &mut Monde, i: usize, niveaux: u8) {
    let c = &mut m.cases[i];
    if let Some(b) = c.bat.clone() {
        if c.niv > niveaux {
            c.niv -= niveaux;
        } else if &*b == "capitale" {
            c.niv = 1;
        } else {
            c.bat = None;
            c.niv = 0;
        }
        m.toucher(i);
    }
}

fn endommager_batiment(m: &mut Monde, i: usize, dmg: f64) {
    if m.cases[i].bat.is_none() {
        return;
    }
    m.cases[i].degats += dmg as f32;
    while m.cases[i].degats >= DEGATS_NIVEAU as f32 && m.cases[i].bat.is_some() {
        m.cases[i].degats -= DEGATS_NIVEAU as f32;
        let avant = m.cases[i].niv;
        reduire_batiment(m, i, 1);
        if m.cases[i].bat.as_deref() == Some("capitale") && avant == 1 {
            m.cases[i].degats = 0.0;
            break;
        }
    }
}

fn apparition(m: &Monde) -> Option<usize> {
    let mut rng = rand::thread_rng();
    let capitales: Vec<usize> = m.pays.values().filter(|p| !p.elimine).map(|p| p.capitale).collect();
    for (dist_cap, dist_terr) in [(9, 3), (7, 2), (5, 1), (3, 1)] {
        let mut candidats = Vec::new();
        for i in 0..m.cases.len() {
            let c = &m.cases[i];
            if c.proprio.is_some() || (c.irradiee as f64) > m.temps || !matches!(c.terrain, T_PLAINE | T_FORET | T_COLLINE | T_DESERT | T_TOUNDRA) {
                continue;
            }
            // Jamais au bord d'un trou noir.
            if m.rayon(i, dist_terr).iter().any(|&v| m.zone_morte(v)) {
                continue;
            }
            let vois = m.voisins(i);
            if vois.iter().filter(|&&v| est_terre(m.cases[v].terrain) && m.cases[v].proprio.is_none()).count() < 5 {
                continue;
            }
            if capitales.iter().any(|&k| m.distance(k, i) < dist_cap) {
                continue;
            }
            if m.rayon(i, dist_terr).iter().any(|&v| m.cases[v].proprio.is_some()) {
                continue;
            }
            candidats.push(i);
        }
        if let Some(&i) = candidats.choose(&mut rng) {
            return Some(i);
        }
    }
    None
}

fn installer_pays(m: &mut Monde, pid: u32, regles: &Regles) -> Result<(), String> {
    let cap = apparition(m).ok_or("Plus aucune terre libre pour fonder une nation.")?;
    m.cases[cap].proprio = Some(pid);
    for v in m.voisins(cap) {
        if est_terre(m.cases[v].terrain) && m.cases[v].proprio.is_none() {
            m.cases[v].proprio = Some(pid);
            m.toucher(v);
        }
    }
    initialiser_pays(m, pid, cap, regles);
    Ok(())
}

/// Le vrai pays k est-il deja dirige par une nation encore en vie ?
pub fn pays_reel_occupe(m: &Monde, k: u8) -> Option<u32> {
    m.pays.values().find(|p| p.pays_reel == k && !p.elimine).map(|p| p.id)
}

/// Carte du monde : la nation prend le vrai pays k, c'est-a-dire toutes
/// ses cases encore libres, et sa capitale a la vraie capitale (ou la
/// case libre du pays la plus proche).
fn installer_pays_reel(m: &mut Monde, pid: u32, k: u8, regles: &Regles) -> Result<(), String> {
    let nom = crate::monde::pays_reels().get(k as usize - 1).map(|p| p.nom.clone()).ok_or("Pays inconnu.")?;
    if let Some(autre) = pays_reel_occupe(m, k).filter(|&a| a != pid) {
        return Err(format!("{} est déjà dirigé par {}.", nom, m.pays[&autre].joueur));
    }
    let libres: Vec<usize> = (0..m.cases.len())
        .filter(|&i| m.region(i) == k && m.cases[i].proprio.is_none() && est_terre(m.cases[i].terrain))
        .collect();
    if libres.is_empty() {
        return Err(format!("Tout le territoire de {} est occupé par d'autres nations.", nom));
    }
    let vraie = m.capitales_reelles.get(k as usize).copied().unwrap_or(usize::MAX);
    let cap = if libres.contains(&vraie) {
        vraie
    } else if vraie < m.cases.len() {
        *libres.iter().min_by_key(|&&i| m.distance(i, vraie)).unwrap()
    } else {
        libres[0]
    };
    for &i in &libres {
        m.cases[i].proprio = Some(pid);
        m.toucher(i);
    }
    m.pays.get_mut(&pid).unwrap().pays_reel = k;
    initialiser_pays(m, pid, cap, regles);
    Ok(())
}

/// Etat de depart d'une nation (capitale deja choisie et possedee).
fn initialiser_pays(m: &mut Monde, pid: u32, cap: usize, regles: &Regles) {
    let maint = maintenant();
    m.cases[cap].proprio = Some(pid);
    m.cases[cap].bat = Some("capitale".into());
    m.cases[cap].niv = 1;
    m.toucher(cap);
    let p = m.pays.get_mut(&pid).unwrap();
    p.capitale = cap;
    p.res = [1500.0, 0.0, 650.0, 0.0, 0.0, 0.0];
    p.pop = 120.0;
    p.influence = 70.0;
    p.recherche_stock = if p.spe == "scientifique" { 160.0 } else { 80.0 };
    p.techs.clear();
    p.amelio.clear();
    p.ur_enrichi = 0.0;
    p.recherche = None;
    p.recherche_prog = 0.0;
    p.file_recherche.clear();
    p.chantiers.clear();
    p.productions.clear();
    p.protection = maint + regles.protection_s;
    p.elimine = false;
    p.troupes = front::TROUPES_DEPART;
    p.stock.clear();
    p.fabrications.clear();
    let mut garnison = BTreeMap::new();
    garnison.insert("infanterie".to_string(), 6);
    deposer_unites(m, pid, cap, &garnison);
    // Habitants des cases prises, pyramide des ages, religion d'Etat.
    demo::installer(m, pid);
}

// ══════════════════════════════════════════════════════════════════
// Fabrication : minerais, raffinerie, fabrique
// ══════════════════════════════════════════════════════════════════
/// Commandes en attente au maximum par atelier.
pub const FILE_FABRICATION: usize = 40;
/// Lignes qui tournent en meme temps dans un atelier, au plus.
pub const LIGNES_MAX: usize = 12;

/// Niveaux cumules d'un atelier : la raffinerie, ou pour la fabrication le
/// complexe industriel (plus les anciennes fabriques).
pub fn niveau_atelier(b: &Bilan, atelier: &str) -> f64 {
    if atelier == "raffinerie" {
        // Sans raffinerie, le complexe industriel raffine aussi, deux fois
        // moins vite : la raffinerie n'est plus qu'un accelerateur.
        let r = b.n("raffinerie");
        if r > 0.0 { r } else { b.n("usine") * 0.5 }
    } else {
        b.n("usine")
    }
}

/// Credits par point de recherche pour acheter un plan au marche.
pub const PRIX_PLAN: f64 = 15.0;

/// Prix d'un plan (technologie, ou « am:<id> » pour le niveau suivant d'une
/// amelioration). None si deja acquis ou inconnu.
pub fn prix_plan(p: &Pays, id: &str) -> Option<f64> {
    let k = if p.spe == "scientifique" { 0.8 } else { 1.0 };
    cout_recherche(p, id).map(|c| (c * PRIX_PLAN * k).round())
}

/// Percee : de temps en temps, les laboratoires avancent d'un coup de
/// 40 minutes de recherche. Une par 12 heures avec un niveau de laboratoire,
/// une par 4 heures avec neuf. Jamais de technologie offerte en entier :
/// l'arbre (et l'arme nucleaire au bout) doit se meriter.
fn inventions(m: &mut Monde, bl: &HashMap<u32, Bilan>, dt: f64, rng: &mut impl Rng) {
    let ids: Vec<u32> = m.pays.keys().copied().collect();
    for pid in ids {
        let p = &m.pays[&pid];
        let Some(b) = bl.get(&pid) else { continue };
        if p.elimine || b.n("laboratoire") <= 0.0 {
            continue;
        }
        let k = (if p.spe == "scientifique" { 2.0 } else { 1.0 }) * (1.0 + fab::effet(&p.stock, "invention"));
        let chance = (b.n("laboratoire").sqrt() / (12.0 * 3600.0) * b.elec_ratio * k * dt).min(0.5);
        if !rng.gen_bool(chance) {
            continue;
        }
        let pts = (b.recherche * 40.0).round();
        let p = m.pays.get_mut(&pid).unwrap();
        // La technologie finale garde son delai : le surplus attend en reserve.
        let texte = match p.recherche.clone().filter(|t| t != TECH_FINALE) {
            Some(t) => {
                p.recherche_prog += pts;
                format!("Percée de vos laboratoires : +{} points sur {}.", pts, nom_recherche(&t).unwrap_or_default())
            }
            None => {
                p.recherche_stock += pts;
                format!("Percée de vos laboratoires : +{} points de recherche.", pts)
            }
        };
        m.evenement(Some(pid), "recherche", texte, None);
    }
}

/// Planifie tout ce qu'il faut pour obtenir `n` x `id` : ce qui manque est
/// raffine (elements) ou fabrique (produits), recursivement. `dispo` est le
/// stock virtuel (deja reserve retire). Rend les lignes, feuilles d'abord.
fn planifier(
    id: &str, n: f64, dispo: &mut HashMap<String, f64>, b: &Bilan,
    plan: &mut Vec<(&'static str, String, u32)>, minerai: &mut HashMap<&'static str, f64>, profondeur: u32,
) -> Result<(), String> {
    if profondeur > 30 {
        return Err("Recette trop profonde.".into());
    }
    let a = dispo.entry(id.to_string()).or_insert(0.0);
    let pris = a.min(n);
    *a -= pris;
    let reste = n - pris;
    if reste <= 1e-9 {
        return Ok(());
    }
    if let Some(e) = fab::element(id) {
        let lots = reste.ceil();
        *minerai.entry(fab::minerai_de(e.categorie)).or_insert(0.0) += lots * fab::minerai_par_element(e);
        plan.push(("raffinerie", id.to_string(), lots as u32));
        *dispo.get_mut(id).unwrap() += lots - reste;
        return Ok(());
    }
    let d = fab::produit(id).ok_or_else(|| format!("{} ne se fabrique pas.", fab::nom_objet(id)))?;
    if d.niveau > b.fab_max {
        return Err(format!("{} demande un complexe industriel de niveau {} (le vôtre : {}).", d.nom, d.niveau, b.fab_max));
    }
    let lots = (reste / d.sortie).ceil();
    if lots > 1000.0 {
        return Err("Quantité trop grande.".into());
    }
    for (i, q) in d.entrees {
        planifier(i, q * lots, dispo, b, plan, minerai, profondeur + 1)?;
    }
    plan.push(("fabrique", id.to_string(), lots as u32));
    *dispo.entry(id.to_string()).or_insert(0.0) += lots * d.sortie - reste;
    Ok(())
}

/// « Tout fabriquer » : lance d'un coup toute la chaine d'un produit. Chaque
/// etape demarre des que les etapes precedentes ont livre leurs matieres.
fn fabriquer_chaine(m: &mut Monde, pid: u32, b: &Bilan, cmd: &Value) -> Result<String, String> {
    let objet = s(cmd, "objet").to_string();
    let qte = u(cmd, "qte").unwrap_or(1).clamp(1, 1000) as f64;
    let d = fab::produit(&objet).ok_or("Recette inconnue.")?;
    let p = &m.pays[&pid];
    if ARMES_ULTIMES.contains(&objet.as_str()) && !p.a(TECH_FINALE) {
        return Err(format!("{} exige la technologie finale « Dissuasion nucléaire » (tout l'arbre de recherche).", d.nom));
    }
    let mut dispo: HashMap<String, f64> = p.stock.clone().into_iter().collect();
    let mut plan = Vec::new();
    let mut minerai = HashMap::new();
    // On vise qte produits EN PLUS de ceux deja en stock.
    dispo.insert(objet.clone(), 0.0);
    planifier(&objet, qte * d.sortie, &mut dispo, b, &mut plan, &mut minerai, 0)?;
    let manque: Vec<String> = minerai
        .iter()
        .filter_map(|(mi, n)| {
            let i = fab::index_minerai(mi)?;
            (p.res[i] + 1e-9 < *n).then(|| format!("{} {}", (n - p.res[i]).ceil(), fab::nom_objet(mi).to_lowercase()))
        })
        .collect();
    if !manque.is_empty() {
        return Err(format!("Pas assez de minerai pour toute la chaîne : il manque {}.", manque.join(", ")));
    }
    if niveau_atelier(b, "fabrique") <= 0.0 {
        return Err("Construisez d'abord un complexe industriel.".into());
    }
    let deja = p.fabrications.len();
    if deja + plan.len() > 2 * FILE_FABRICATION {
        return Err(format!("Trop d'étapes en attente ({} + {}).", deja, plan.len()));
    }
    let etapes = plan.len();
    for (atelier, id, lots) in plan {
        let unite = if atelier == "raffinerie" {
            fab::recette_raffinage(&id).map(|r| r.2).unwrap_or(2.0)
        } else {
            fab::produit(&id).map(|d| d.temps).unwrap_or(10.0)
        };
        let fid = m.nouvel_id();
        let t = duree_lot(unite, lots);
        m.pays.get_mut(&pid).unwrap().fabrications.push(Fabrication {
            id: fid, atelier: atelier.into(), objet: id, qte: lots, reste: t, total: t, auto: false, cible: 0.0, paye: false,
        });
    }
    Ok(format!("Chaîne lancée : {} × {} en {} étapes.", qte * d.sortie, d.nom, etapes))
}

/// Matieres consommees par une commande (rendues si on l'annule).
fn entrees_fabrication(atelier: &str, objet: &str, qte: u32) -> Vec<(String, f64)> {
    let q = qte as f64;
    if atelier == "raffinerie" {
        fab::recette_raffinage(objet).map(|(m, n, _)| vec![(m.to_string(), n * q)]).unwrap_or_default()
    } else {
        fab::produit(objet).map(|p| p.entrees.iter().map(|(i, n)| (i.to_string(), n * q)).collect()).unwrap_or_default()
    }
}

fn commander_fabrication(m: &mut Monde, pid: u32, b: &Bilan, action: &str, cmd: &Value) -> Result<String, String> {
    let objet = s(cmd, "objet").to_string();
    let qte = u(cmd, "qte").unwrap_or(1).clamp(1, 1000) as u32;
    let auto = cmd.get("auto").and_then(|v| v.as_bool()).unwrap_or(false);
    let cible = cmd.get("cible").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 1e7);
    let (atelier, temps, nom) = if action == "raffiner" {
        let (_, _, t) = fab::recette_raffinage(&objet).ok_or("La raffinerie ne sait pas produire ça.")?;
        ("raffinerie", duree_lot(t, qte), fab::nom_objet(&objet))
    } else {
        let d = fab::produit(&objet).ok_or("Recette inconnue.")?;
        if ARMES_ULTIMES.contains(&objet.as_str()) && !m.pays[&pid].a(TECH_FINALE) {
            return Err(format!("{} exige la technologie finale « Dissuasion nucléaire » (tout l'arbre de recherche).", d.nom));
        }
        if b.fab_max < d.niveau {
            return Err(format!("{} demande un complexe industriel de niveau {} (le vôtre : {}).", d.nom, d.niveau, b.fab_max));
        }
        ("fabrique", duree_lot(d.temps, qte), d.nom.to_string())
    };
    if niveau_atelier(b, atelier) <= 0.0 {
        return Err(if atelier == "raffinerie" { "Construisez d'abord une raffinerie." } else { "Construisez d'abord un complexe industriel." }.into());
    }
    let p = m.pays.get(&pid).unwrap();
    if p.fabrications.iter().filter(|f| f.atelier == atelier).count() >= FILE_FABRICATION {
        return Err(format!("File pleine ({} commandes).", FILE_FABRICATION));
    }
    let entrees = entrees_fabrication(atelier, &objet, qte);
    let manquants: Vec<String> = entrees
        .iter()
        .filter(|(i, n)| fab::possede(p, i) + 1e-9 < *n)
        .map(|(i, n)| format!("{} {}", (n - fab::possede(p, i)).ceil(), fab::nom_objet(i)))
        .collect();
    // Il manque des matieres pour une fabrication simple : on lance toute la
    // chaine (raffinage des elements, etapes intermediaires) avec le minerai.
    if !manquants.is_empty() && !auto && atelier == "fabrique" {
        return fabriquer_chaine(m, pid, b, cmd);
    }
    // Une ligne automatique peut attendre ses matieres ; une commande simple non.
    if !manquants.is_empty() && !auto {
        return Err(format!("Il manque : {}.", manquants.join(", ")));
    }
    let id = m.nouvel_id();
    let p = m.pays.get_mut(&pid).unwrap();
    let paye = manquants.is_empty();
    if paye {
        for (i, n) in &entrees {
            fab::retirer(p, i, *n);
        }
    }
    p.fabrications.push(Fabrication { id, atelier: atelier.into(), objet, qte, reste: temps, total: temps, auto, cible, paye });
    Ok(if auto {
        format!("Ligne automatique : {} × {} en continu{}.", qte, nom, if cible > 0.0 { format!(" (jusqu'à {} en stock)", cible) } else { String::new() })
    } else {
        format!("{} × {} commandés.", qte, nom)
    })
}

/// Une seconde de vie economique « materielle » d'un pays : extraction des
/// minerais, desintegration des legendaires, avancee des deux ateliers.
/// Rend les messages a afficher dans le journal.
/// Duree d'un lot de `qte` (secondes a la vitesse d'un niveau d'atelier) :
/// les grandes series vont plus vite a l'unite (qte^0,75 au lieu de qte).
pub fn duree_lot(unite: f64, qte: u32) -> f64 {
    unite * (qte.max(1) as f64).powf(0.75)
}

/// Lignes qui tournent en parallele dans un atelier : une par niveau.
pub fn lignes_atelier(b: &Bilan, atelier: &str) -> usize {
    (niveau_atelier(b, atelier).ceil() as usize).min(LIGNES_MAX)
}

/// Production des ateliers : chaque ligne active avance a la vitesse d'un
/// niveau d'atelier ; une ligne automatique terminee repart d'elle-meme des
/// que ses matieres sont la. Rend les messages a afficher dans le journal.
fn fabriquer(p: &mut Pays, b: &Bilan, dt: f64) -> Vec<String> {
    let r = b.elec_ratio;
    fab::desintegrer(&mut p.stock, dt);
    let vitesse = r * (1.0 + 0.07 * p.niv("robotique"));
    let mut msgs = Vec::new();
    for atelier in ["raffinerie", "fabrique"] {
        let lignes = lignes_atelier(b, atelier);
        // Toute la puissance de l'atelier (un niveau = une unite de vitesse)
        // est partagee entre les lignes actives : une commande seule profite
        // de tous les niveaux.
        let mut choisies = Vec::new();
        for k in 0..p.fabrications.len() {
            if p.fabrications[k].atelier != atelier || choisies.len() >= lignes {
                continue;
            }
            // Ligne automatique en attente : preleve les matieres du lot suivant.
            if !p.fabrications[k].paye {
                let f = &p.fabrications[k];
                let plein = f.cible > 0.0 && fab::possede(p, &f.objet) >= f.cible;
                let entrees = entrees_fabrication(&f.atelier, &f.objet, f.qte);
                if plein || !entrees.iter().all(|(i, n)| fab::possede(p, i) + 1e-9 >= *n) {
                    continue;
                }
                for (i, n) in &entrees {
                    fab::retirer(p, i, *n);
                }
                p.fabrications[k].paye = true;
            }
            choisies.push(k);
        }
        if !choisies.is_empty() {
            let part = vitesse * niveau_atelier(b, atelier) / choisies.len() as f64;
            for &k in &choisies {
                p.fabrications[k].reste -= dt * part;
            }
        }
        let mut k = 0;
        while k < p.fabrications.len() {
            let f = &p.fabrications[k];
            if f.atelier != atelier || !f.paye || f.reste > 0.0 {
                k += 1;
                continue;
            }
            let (objet, q, auto) = (f.objet.clone(), f.qte as f64, f.auto);
            let sortie = if atelier == "raffinerie" { q } else { fab::produit(&objet).map(|d| d.sortie).unwrap_or(1.0) * q };
            fab::ajouter(&mut p.stock, &objet, sortie);
            if auto {
                let f = &mut p.fabrications[k];
                f.reste = f.total;
                f.paye = false;
                k += 1;
            } else {
                p.fabrications.remove(k);
                let quoi = if atelier == "raffinerie" { "Raffinage" } else { "Fabrication" };
                msgs.push(format!("{} terminé : {} × {}.", quoi, sortie, fab::nom_objet(&objet)));
            }
        }
    }
    msgs
}

/// Bombe a trou noir ou a antimatiere, tiree depuis un silo (portee
/// illimitee, impossible a intercepter).
fn arme_speciale(m: &mut Monde, pid: u32, cmd: &Value, regles: &Regles) -> Result<String, String> {
    let objet = s(cmd, "objet").to_string();
    if !matches!(objet.as_str(), "bombe_trou_noir" | "bombe_antimatiere" | "generateur_point_zero") {
        return Err("Arme inconnue.".into());
    }
    if !m.pays.get(&pid).map(|p| p.a(TECH_FINALE)).unwrap_or(false) {
        return Err("Les armes ultimes exigent la technologie finale « Dissuasion nucléaire ».".into());
    }
    let cible = u(cmd, "cible").ok_or("Cible manquante.")? as usize;
    if cible >= m.cases.len() {
        return Err("Cible invalide.".into());
    }
    // Le generateur de point zero peut viser n'importe quelle case (meme la votre) ;
    // les autres armes speciales exigent une nation ennemie en guerre.
    if objet != "generateur_point_zero" && !m.cases[cible].proprio.map(|o| hostile(m, pid, o)).unwrap_or(false) {
        return Err("La cible doit appartenir à une nation en guerre avec vous.".into());
    }
    crate::equilibre::viser(m, pid, m.cases[cible].proprio, maintenant())?;
    if fab::qte(&m.pays[&pid].stock, &objet) < 1.0 {
        return Err(format!("Aucune {} en stock : fabriquez-en une.", fab::nom_objet(&objet).to_lowercase()));
    }
    let depart = (0..m.cases.len())
        .filter(|&i| m.cases[i].proprio == Some(pid) && m.cases[i].bat.as_deref() == Some("silo"))
        .min_by_key(|&i| m.distance(i, cible))
        .ok_or("Il faut un silo à missiles pour tirer.")?;
    fab::ajouter(&mut m.pays.get_mut(&pid).unwrap().stock, &objet, -1.0);
    let duree = (m.distance(depart, cible) as f64 / 12.0 * 60.0).max(10.0);
    let mid = m.nouvel_id();
    m.missiles.insert(mid, MissileVol {
        id: mid, proprio: pid, genre: objet.clone(), depart, cible, progres: 0.0, duree,
        matiere: 0.0, explosifs: 0.0, fissile: String::new(), ogive: String::new(), vu: true,
    });
    let nom = m.nom_pays(pid);
    let quoi = fab::nom_objet(&objet);
    m.evenement(None, "nucleaire", format!("ALERTE MONDIALE : {} a lancé une {} !", nom, quoi.to_lowercase()), Some(cible));
    crate::diplomatie::tir_nucleaire(m, pid);
    Ok(format!("{} lancée, impact dans {} s.", quoi, (duree / regles.vitesse).round()))
}

/// Pertes de population et de troupes d'une frappe : proportionnelles a la
/// densite de chaque pays touche et au nombre de ses cases dans la zone.
/// `zone` : (case, letalite 0..1). Rend les morts (milliers d'habitants).
fn pertes_frappe(m: &mut Monde, zone: &[(usize, f64)]) -> f64 {
    let mut touches: HashMap<u32, f64> = HashMap::new();
    for &(v, letal) in zone {
        if let Some(o) = m.cases[v].proprio {
            *touches.entry(o).or_insert(0.0) += letal;
        }
    }
    // Les habitants des cases touchees meurent (en milliers ; la population
    // des nations suit au prochain calcul demographique).
    let mut morts = 0.0;
    for &(v, letal) in zone {
        let c = &mut m.cases[v];
        let tues = c.hab as f64 * letal.clamp(0.0, 1.0);
        c.hab = (c.hab as f64 - tues).max(0.0) as f32;
        morts += tues / 1000.0;
    }
    for (o, poids) in touches {
        let cases = m.cases.iter().filter(|c| c.proprio == Some(o)).count().max(1) as f64;
        if let Some(p) = m.pays.get_mut(&o) {
            p.troupes = (p.troupes - p.troupes / cases * poids).max(0.0);
        }
    }
    morts
}

/// Rayon (cases) du cratere creuse par l'antimatiere : il devient de la mer.
pub const RAYON_CRATERE: i64 = 1;

/// Impact d'une bombe a trou noir ou a antimatiere.
fn frappe_speciale(m: &mut Monde, pid: u32, genre: &str, cible: usize) {
    let trou_noir = genre == "bombe_trou_noir";
    let point_zero = genre == "generateur_point_zero";
    let zone: Vec<(usize, f64)> = m.rayon(cible, 3).into_iter().map(|v| (v, if trou_noir { 0.98 } else { 0.9 })).collect();
    let defenseur = m.cases[cible].proprio;
    let morts = pertes_frappe(m, &zone);
    let mut rng = rand::thread_rng();
    for &(v, _) in &zone {
        m.armees.retain(|_, a| a.case != v);
        let c = &mut m.cases[v];
        c.bat = None;
        c.niv = 0;
        // Toutes ces armes prennent la zone, meme au tireur (plus de proprietaire).
        let ancien = c.proprio.take();
        if point_zero {
            // Bombe a point zero : souleve des montagnes et fait jaillir de
            // nouveaux gisements de minerai ; aucune irradiation.
            c.terrain = T_MONTAGNE;
            // Chaque case touchee recoit un gisement (legendaire ou rare).
            c.depot = if rng.gen_range(0..100) < 30 { D_METEORITE } else { D_TERRES_RARES };
        } else if trou_noir {
            // Zone morte : plus personne, plus rien ne s'y construit.
            c.irradiee = (m.temps + 3600.0) as f32;
        } else {
            c.irradiee = (m.temps + 1200.0) as f32;
        }
        if let Some(o) = ancien {
            if let Some(p) = m.pays.get_mut(&o) {
                p.chantiers.retain(|x| x.case != v);
                p.productions.retain(|x| x.case != v);
            }
        }
        m.toucher(v);
    }
    // Le trou noir reste sur la carte et grossira (voir trous_noirs()).
    if trou_noir {
        avaler(m, cible, m.portee(3.0));
        let id = m.nouvel_id();
        m.trous_noirs.push(TrouNoir { id, case: cible, rayon: 3.0 });
    }
    // Antimatiere : l'annihilation creuse un cratere au centre, que l'eau envahit.
    if !trou_noir && !point_zero {
        for v in m.rayon(cible, m.portee(RAYON_CRATERE as f64)) {
            m.cases[v].terrain = T_MER;
            m.cases[v].depot = D_AUCUN;
            m.toucher(v);
        }
    }
    // Les capitales avalees se replient ailleurs.
    let sans_capitale: Vec<u32> = m.pays.values().filter(|p| !p.elimine && m.cases[p.capitale].proprio != Some(p.id)).map(|p| p.id).collect();
    for o in sans_capitale {
        relocaliser_capitale(m, o);
    }
    m.effets.push(Effet { genre: if trou_noir { "trou_noir" } else if point_zero { "antimatiere" } else { "antimatiere" }.into(), case: cible, rayon: 3 });
    let nom_att = m.nom_pays(pid);
    let cible_nom = defenseur.map(|d| m.nom_pays(d)).unwrap_or_else(|| "une zone neutre".into());
    let quoi = if trou_noir { "UN TROU NOIR A AVALÉ" } else if point_zero { "LE GÉNÉRATEUR DE POINT ZÉRO a bouleversé" } else { "ANNIHILATION : l'antimatière a frappé" };
    m.evenement(None, "nucleaire", format!("{} {} (tiré par {}) : {} milliers de morts.", quoi, cible_nom, nom_att, morts.round()), Some(cible));
}

// ══════════════════════════════════════════════════════════════════
// Tick
// ══════════════════════════════════════════════════════════════════
pub fn tick(m: &mut Monde, dt: f64) -> HashMap<u32, Bilan> {
    m.temps += dt;
    let mut rng = rand::thread_rng();
    let bl = bilans(m);
    m.nb_cases = bl.iter().map(|(&k, b)| (k, b.cases as usize)).collect();
    let maint = maintenant();
    let dm = dt / 60.0;

    // ── Economie, recherche, chantiers, productions ──
    let ids: Vec<u32> = m.pays.keys().copied().collect();
    let mut nouvelles_unites: Vec<(u32, usize, String, u32)> = Vec::new();
    let mut chantiers_finis: Vec<(u32, Chantier)> = Vec::new();
    let mut techs_finies: Vec<(u32, String)> = Vec::new();
    let mut desertion: Vec<u32> = Vec::new();
    let mut evts_fab: Vec<(u32, String)> = Vec::new();

    for pid in &ids {
        let Some(b) = bl.get(pid) else { continue };
        let p = m.pays.get_mut(pid).unwrap();
        if p.elimine {
            continue;
        }
        if p.nb_bat != b.niv {
            p.nb_bat = b.niv.clone();
        }
        // Le stockage limite seulement ce que la PRODUCTION ajoute : ce qui
        // est deja au-dessus (dons de l'admin, achats, butin) n'est pas perdu.
        for i in 0..NB_RES {
            let delta = (b.prod[i] - b.conso[i]) * dm;
            // Pas de limite a l'argent : seuls les minerais ont un stockage.
            let plafond = if i == CR { f64::INFINITY } else { b.stock };
            p.res[i] = if delta > 0.0 {
                if p.res[i] >= plafond { p.res[i] } else { (p.res[i] + delta).min(plafond) }
            } else {
                (p.res[i] + delta).max(0.0)
            };
        }
        if p.res[CR] <= 0.0 && b.prod[CR] < b.conso[CR] {
            desertion.push(*pid);
        }
        // Population : voir demographie.rs (appele plus bas).
        p.influence = (p.influence + b.influence * dm).min(1000.0);

        // Uranium : enrichissement puis consommation des centrales
        let capacite = b.n("enrichissement") * b.elec_ratio * dm;
        let brut = (capacite * 1.5).min(p.res[UR]);
        p.res[UR] -= brut;
        p.ur_enrichi = (p.ur_enrichi + brut / 1.5).min(b.stock);
        p.ur_enrichi = (p.ur_enrichi - 0.4 * b.n("centrale_nucleaire") * dm).max(0.0);

        // Recherche
        let pts = b.recherche * dm;
        match p.recherche.clone() {
            Some(t) => {
                p.recherche_prog += pts;
                let cout = cout_recherche(p, &t).unwrap_or(0.0);
                // Technologie finale : jamais plus vite que DUREE_FINALE.
                if t == TECH_FINALE {
                    let maint = maintenant();
                    if p.recherche_debut <= 0 {
                        p.recherche_debut = maint;
                    }
                    let plafond = cout * ((maint - p.recherche_debut) as f64 / DUREE_FINALE as f64).min(1.0);
                    if p.recherche_prog > plafond {
                        p.recherche_stock += p.recherche_prog - plafond;
                        p.recherche_prog = plafond;
                    } else {
                        // La reserve de points sert au fil du temps.
                        let pris = p.recherche_stock.max(0.0).min(plafond - p.recherche_prog);
                        p.recherche_stock -= pris;
                        p.recherche_prog += pris;
                    }
                }
                if p.recherche_prog >= cout {
                    let surplus = p.recherche_prog - cout;
                    match t.strip_prefix("am:") {
                        Some(a) => *p.amelio.entry(a.to_string()).or_insert(0) += 1,
                        None => p.techs.push(t.clone()),
                    }
                    p.recherche = None;
                    p.recherche_prog = 0.0;
                    p.recherche_stock += surplus;
                    techs_finies.push((*pid, t));
                    // Suivante dans la file
                    while !p.file_recherche.is_empty() {
                        let n = p.file_recherche.remove(0);
                        if let Some(c) = cout_recherche(p, &n) {
                            let pris = p.recherche_stock.min(c);
                            p.recherche_stock -= pris;
                            p.recherche_prog = pris;
                            p.recherche = Some(n);
                            p.recherche_debut = maintenant();
                            break;
                        }
                    }
                }
            }
            None => p.recherche_stock += pts,
        }

        // Chantiers : plus de file d'attente, tous avancent en meme temps.
        let vit = b.vitesse * dt;
        for c in p.chantiers.iter_mut() {
            c.reste -= vit;
        }

        // Minerais, raffinerie, fabrique, desintegration des legendaires.
        for t in fabriquer(p, b, dt) {
            evts_fab.push((*pid, t));
        }
        let (finis, encours): (Vec<Chantier>, Vec<Chantier>) = p.chantiers.drain(..).partition(|c| c.reste <= 0.0);
        p.chantiers = encours;
        for c in finis {
            chantiers_finis.push((*pid, c));
        }

        // Productions : une file par batiment producteur
        let robot = 1.0 + 0.07 * p.niv("robotique");
        let mut vues: HashSet<usize> = HashSet::new();
        for pr in p.productions.iter_mut() {
            if vues.insert(pr.case) {
                let niv = m.cases[pr.case].niv.max(1) as f64;
                pr.reste -= dt * (1.0 + 0.25 * (niv - 1.0)) * (1.0 + (b.vitesse - 1.0) * 0.5) * robot;
            }
        }
        let (faites, restantes): (Vec<Production>, Vec<Production>) = p.productions.drain(..).partition(|x| x.reste <= 0.0);
        p.productions = restantes;
        for f in faites {
            nouvelles_unites.push((*pid, f.case, f.unite, f.qte));
        }
    }

    for (pid, t) in evts_fab {
        m.evenement(Some(pid), "construction", t, None);
    }
    for (pid, t) in techs_finies {
        let nom = match t.strip_prefix("am:") {
            Some(a) => format!("{} niveau {}", nom_recherche(&t).unwrap_or_default(), m.pays[&pid].niv(a)),
            None => nom_recherche(&t).unwrap_or_default(),
        };
        if let Some(p) = m.pays.get_mut(&pid) {
            crate::strategie::compter(p, "techs", 1.0);
        }
        m.evenement(Some(pid), "recherche", format!("Recherche terminée : {}.", nom), None);
    }

    for (pid, c) in chantiers_finis {
        let i = c.case;
        if m.cases[i].proprio != Some(pid) {
            continue;
        }
        let deja = m.cases[i].bat.clone();
        if deja.is_some() && deja.as_deref() != Some(c.bat.as_str()) {
            continue;
        }
        if c.bat == "centrale_nucleaire" && !m.pays[&pid].a("ind_nucleaire_civil") && rng.gen_bool(RISQUE_ACCIDENT) {
            accident_nucleaire(m, pid, i, &mut rng);
            continue;
        }
        m.cases[i].bat = Some(c.bat.as_str().into());
        m.cases[i].niv = c.niv;
        m.cases[i].degats = 0.0;
        m.toucher(i);
        let nom = bat(&c.bat).map(|d| d.nom).unwrap_or("?");
        if let Some(p) = m.pays.get_mut(&pid) {
            crate::strategie::compter(p, "batiments", 1.0);
        }
        m.evenement(Some(pid), "construction", format!("{} niveau {} terminé.", nom, c.niv), Some(i));
    }

    for (pid, case, u, qte) in nouvelles_unites {
        let def = unite(&u);
        let ok = m.cases[case].proprio == Some(pid) && def.map(|d| m.cases[case].bat.as_deref() == Some(d.batiment)).unwrap_or(false);
        if !ok {
            continue;
        }
        let mut lot = BTreeMap::new();
        lot.insert(u.clone(), qte);
        deposer_unites(m, pid, case, &lot);
        if let Some(p) = m.pays.get_mut(&pid) {
            crate::strategie::compter(p, "unites", qte as f64);
        }
        let nom = def.map(|d| d.nom).unwrap_or("?");
        m.evenement(Some(pid), "militaire", format!("{} × {} prêts au combat.", qte, nom), Some(case));
    }

    // Desertion faute de solde : environ une unite par type toutes les 2 min.
    for pid in desertion {
        let ids_a: Vec<u32> = m.armees.values().filter(|a| a.proprio == pid).map(|a| a.id).collect();
        let mut parti = false;
        for id in ids_a {
            let a = m.armees.get_mut(&id).unwrap();
            for n in a.unites.values_mut() {
                if *n > 0 && rng.gen::<f64>() < 0.05 * dm * 10.0 {
                    *n -= 1;
                    parti = true;
                }
            }
            a.unites.retain(|_, n| *n > 0);
        }
        if parti && rng.gen::<f64>() < 0.2 {
            m.evenement(Some(pid), "alerte", "Caisses vides : des soldats désertent faute de solde !".into(), None);
        }
    }

    // ── Diplomatie : expirations ──
    m.propositions.retain(|p| maint - p.t < DUREE_PROPOSITION);
    let expirees: Vec<String> = m
        .relations
        .iter()
        .filter(|(_, r)| r.etat == Etat::Pna && r.jusqu <= maint)
        .map(|(k, _)| k.clone())
        .collect();
    for k in expirees {
        if let Some(r) = m.relations.get_mut(&k) {
            r.etat = Etat::Paix;
            r.depuis = maint;
        }
    }

    // ── Mouvements ──
    mouvements(m, dt);
    // ── Combats ──
    combats(m, dt);
    // ── Bombardements ──
    bombardements(m, dt);
    // ── Missions aeriennes ──
    missions(m, dt, &mut rng);
    // ── Missiles ──
    missiles(m, dt, &mut rng);
    nuages(m, dt, &mut rng);
    trous_noirs(m, dt);
    inventions(m, &bl, dt, &mut rng);
    // ── Troupes et offensives (facon OpenFront) ──
    front::reserves(m, &bl, dt);
    crate::entrainement::evoluer(m, &bl, dt);
    crate::missiles::evoluer(m);
    crate::marine::evoluer(m);
    crate::satellites::evoluer(m);
    crate::generaux::evoluer(m, dt);
    crate::bataille::repartir(m, dt);
    front::avancer(m, dt);
    demo::evoluer(m, &bl, dt);
    crate::opinion::evoluer(m, &bl, dt);
    crate::strategie::evoluer(m, &bl, dt);
    crate::diplomatie::evoluer(m, dt);
    crate::equilibre::evoluer(m, &bl, dt);
    crate::routes::evoluer(m, dt);
    crate::gazette::evoluer(m, &bl, dt);
    crate::invitations::evoluer(m, dt);
    crate::etapes::evoluer(m, dt);
    demo::religions(m, dt, &mut rng);
    if (m.temps / 5.0).floor() != ((m.temps - dt) / 5.0).floor() {
        encerclements(m);
    }

    m.armees.retain(|_, a| !a.unites.is_empty());

    // ── Marche : marche aleatoire, chocs, retour lent vers la reference ──
    marche(m, dt, &mut rng);

    // ── Eliminations ──
    let elimines: Vec<u32> = m
        .pays
        .values()
        .filter(|p| !p.elimine && bl.get(&p.id).map(|b| b.cases == 0).unwrap_or(false))
        .map(|p| p.id)
        .collect();
    for pid in elimines {
        eliminer(m, pid);
    }

    // Les bilans sont recalcules apres la simulation pour l'envoi.
    bilans(m)
}

/// Retire une nation et rend toutes ses terres neutres (administration).
fn supprimer_pays(m: &mut Monde, cible: u32) {
    for c in m.cases.iter_mut().filter(|c| c.proprio == Some(cible)) {
        c.proprio = None;
        if c.bat.is_some() {
            c.bat = None;
            c.niv = 0;
        }
    }
    for i in 0..m.cases.len() {
        if m.cases[i].proprio.is_none() {
            m.toucher(i);
        }
    }
    eliminer(m, cible);
    m.attaques.retain(|_, a| a.cible != Some(cible));
    m.pays.remove(&cible);
}

fn eliminer(m: &mut Monde, pid: u32) {
    m.armees.retain(|_, a| a.proprio != pid);
    m.attaques.retain(|_, a| a.de != pid);
    m.missions.retain(|_, a| a.proprio != pid);
    quitter_bloc(m, pid);
    crate::diplomatie::oublier(m, pid);
    let nom = m.nom_pays(pid);
    if let Some(p) = m.pays.get_mut(&pid) {
        p.elimine = true;
        p.chantiers.clear();
        p.productions.clear();
    }
    m.relations.retain(|k, _| !k.split('-').any(|x| x == pid.to_string()));
    m.evenement(None, "guerre", format!("{} a été rayé de la carte.", nom), None);
    m.evenement(Some(pid), "alerte", "Votre nation a été anéantie. Vous pouvez en refonder une.".into(), None);
}

fn mouvements(m: &mut Monde, dt: f64) {
    let ids: Vec<u32> = m.armees.keys().copied().collect();
    for id in ids {
        let Some(a) = m.armees.get(&id) else { continue };
        if a.chemin.is_empty() || a.assaut.is_some() {
            continue;
        }
        let pid = a.proprio;
        let dom = domaine(a);
        let suivante = a.chemin[0];
        let amphibie = dom == DOM_TERRE && m.pays.get(&pid).map(|p| p.a("mil_amphibie")).unwrap_or(false);
        let cout = match cout_case(m, pid, dom, amphibie, suivante) {
            Some(c) => c,
            None => {
                let a = m.armees.get_mut(&id).unwrap();
                a.chemin.clear();
                a.progres = 0.0;
                m.evenement(Some(pid), "alerte", "Déplacement interrompu : passage refusé.".into(), Some(suivante));
                continue;
            }
        };
        let vitesse = vitesse_armee(a);
        let a = m.armees.get_mut(&id).unwrap();
        a.progres += dt * vitesse / 60.0 / cout;
        if a.progres < 1.0 {
            continue;
        }
        // Arrivee sur la case suivante : y a-t-il des ennemis ?
        let ennemis = m
            .armees
            .values()
            .any(|x| x.case == suivante && est_combattante(x) && hostile(m, pid, x.proprio));
        if ennemis {
            let a = m.armees.get_mut(&id).unwrap();
            a.assaut = Some(suivante);
            a.progres = 1.0;
            continue;
        }
        let a = m.armees.get_mut(&id).unwrap();
        a.case = suivante;
        a.chemin.remove(0);
        a.progres = if a.chemin.is_empty() { 0.0 } else { a.progres - 1.0 };
        let c = &m.cases[suivante];
        if dom == DOM_TERRE && est_terre(c.terrain) {
            if let Some(o) = c.proprio {
                if o != pid && m.en_guerre(pid, o) {
                    capturer(m, pid, suivante);
                }
            }
        }
    }
}

fn combats(m: &mut Monde, dt: f64) {
    // 1. Assauts : armees qui attaquent une case voisine.
    let mut cibles: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    for a in m.armees.values() {
        if let Some(t) = a.assaut {
            cibles.entry(t).or_default().push(a.id);
        }
    }
    // 2. Armees ennemies sur une meme case (rencontres en mer...).
    let mut par_case: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    for a in m.armees.values() {
        if est_combattante(a) && a.assaut.is_none() {
            par_case.entry(a.case).or_default().push(a.id);
        }
    }

    let mut engagements: Vec<(usize, Vec<u32>, Vec<u32>, bool)> = Vec::new();
    for (t, att) in cibles {
        let Some(chef) = att.first().and_then(|i| m.armees.get(i)).map(|a| a.proprio) else { continue };
        let def: Vec<u32> = m
            .armees
            .values()
            .filter(|x| x.case == t && est_combattante(x) && hostile(m, chef, x.proprio))
            .map(|x| x.id)
            .collect();
        engagements.push((t, att, def, true));
    }
    for (t, ids) in par_case {
        if ids.len() < 2 {
            continue;
        }
        let chef = m.armees[&ids[0]].proprio;
        let (a, b): (Vec<u32>, Vec<u32>) = ids.iter().partition(|i| {
            let o = m.armees[i].proprio;
            !hostile(m, chef, o)
        });
        if !b.is_empty() {
            engagements.push((t, a, b, false));
        }
    }

    for (case, att, def, assaut) in engagements {
        let att: Vec<u32> = att.into_iter().filter(|i| m.armees.contains_key(i)).collect();
        let def: Vec<u32> = def.into_iter().filter(|i| m.armees.get(i).map(|a| !a.unites.is_empty()).unwrap_or(false)).collect();
        if att.is_empty() {
            continue;
        }
        if def.is_empty() {
            // Plus personne en face : l'assaut se transforme en avance.
            for id in &att {
                if let Some(a) = m.armees.get_mut(id) {
                    a.assaut = None;
                }
            }
            continue;
        }
        let proprio_att = m.armees[&att[0]].proprio;
        let proprio_def = m.armees[&def[0]].proprio;

        let (at, am, adef, _) = composition(m, &att);
        let (dt_, dm_, ddef, _) = composition(m, &def);
        let c = &m.cases[case];
        let mut bonus = 0.0;
        if assaut && est_terre(c.terrain) {
            bonus += TERRAINS[c.terrain as usize].defense;
            if c.bat.as_deref() == Some("fort") && c.proprio == Some(proprio_def) {
                bonus += 0.3 * c.niv as f64;
            }
            if c.bat.as_deref() == Some("capitale") && c.proprio == Some(proprio_def) {
                bonus += 0.25;
            }
            if c.proprio == Some(proprio_def) && m.pays.get(&proprio_def).map(|p| p.spe == "forteresse").unwrap_or(false) {
                bonus += 0.25;
            }
        }
        let feu_att = puissance_feu(m, &att, dt_, dm_);
        let feu_def = puissance_feu(m, &def, at, am);
        let dmg_def = feu_att * K_COMBAT * dt * 60.0 / (60.0 + ddef * (1.0 + bonus));
        let dmg_att = feu_def * K_COMBAT * dt * 60.0 / (60.0 + adef);

        let (_, p_def) = blesser_armees(m, &def, dmg_def);
        let (_, p_att) = blesser_armees(m, &att, dmg_att);
        if let Some(p) = m.pays.get_mut(&proprio_att) {
            p.stats.unites_detruites += p_def;
            p.stats.unites_perdues += p_att;
        }
        if let Some(p) = m.pays.get_mut(&proprio_def) {
            p.stats.unites_detruites += p_att;
            p.stats.unites_perdues += p_def;
        }

        let def_vivant = def.iter().any(|i| m.armees.get(i).map(|a| !a.unites.is_empty()).unwrap_or(false));
        let att_vivant = att.iter().any(|i| m.armees.get(i).map(|a| !a.unites.is_empty()).unwrap_or(false));
        if !def_vivant {
            for id in &att {
                if let Some(a) = m.armees.get_mut(id) {
                    a.assaut = None;
                }
            }
            if let Some(p) = m.pays.get_mut(&proprio_att) { p.stats.combats_gagnes += 1; }
            if let Some(p) = m.pays.get_mut(&proprio_def) { p.stats.combats_perdus += 1; }
            let (na, nd) = (m.nom_pays(proprio_att), m.nom_pays(proprio_def));
            m.evenement(Some(proprio_att), "victoire", format!("Victoire : les forces de {} ont été écrasées.", nd), Some(case));
            m.evenement(Some(proprio_def), "alerte", format!("Défaite : vos troupes ont été anéanties par {}.", na), Some(case));
            m.effets.push(Effet { genre: "bataille".into(), case, rayon: 0 });
        } else if !att_vivant {
            if let Some(p) = m.pays.get_mut(&proprio_def) { p.stats.combats_gagnes += 1; }
            if let Some(p) = m.pays.get_mut(&proprio_att) { p.stats.combats_perdus += 1; }
            let (na, nd) = (m.nom_pays(proprio_att), m.nom_pays(proprio_def));
            m.evenement(Some(proprio_def), "victoire", format!("L'assaut de {} a été repoussé.", na), Some(case));
            m.evenement(Some(proprio_att), "alerte", format!("Votre assaut contre {} a échoué.", nd), Some(case));
        } else if rand::thread_rng().gen::<f64>() < 0.25 {
            m.effets.push(Effet { genre: "combat".into(), case, rayon: 0 });
        }
    }
    m.armees.retain(|_, a| !a.unites.is_empty());
}

fn bombardements(m: &mut Monde, dt: f64) {
    let ids: Vec<u32> = m.armees.values().filter(|a| a.bombarde.is_some()).map(|a| a.id).collect();
    for id in ids {
        let Some(a) = m.armees.get(&id) else { continue };
        let cible = a.bombarde.unwrap();
        let pid = a.proprio;
        let d = m.distance(a.case, cible) as f64;
        let Some(p) = m.pays.get(&pid) else { continue };
        let (mut feu_sol, mut feu_mer) = (0.0, 0.0);
        for (t, n) in &a.unites {
            let Some(u) = unite(t) else { continue };
            if u.portee >= d && u.portee > 0.0 && u.domaine != DOM_AIR && u.domaine != DOM_MISSILE {
                feu_sol += *n as f64 * u.att_sol * mod_attaque(p, u);
                feu_mer += *n as f64 * u.att_mer * mod_attaque(p, u);
            }
        }
        if feu_sol + feu_mer <= 0.0 {
            continue;
        }
        let ennemis: Vec<u32> = m
            .armees
            .values()
            .filter(|x| x.case == cible && hostile(m, pid, x.proprio))
            .map(|x| x.id)
            .collect();
        if !ennemis.is_empty() {
            let (t, s, def, _) = composition(m, &ennemis);
            let tot = (t + s).max(1.0);
            let feu = feu_sol * t / tot + feu_mer * s / tot;
            let dmg = feu * K_COMBAT * 0.7 * dt * 60.0 / (60.0 + def);
            let (_, pu) = blesser_armees(m, &ennemis, dmg);
            if let Some(p) = m.pays.get_mut(&pid) {
                p.stats.unites_detruites += pu;
            }
        } else if let Some(o) = m.cases[cible].proprio {
            if hostile(m, pid, o) {
                endommager_batiment(m, cible, feu_sol * K_COMBAT * 0.35 * dt);
            } else {
                m.armees.get_mut(&id).unwrap().bombarde = None;
                continue;
            }
        }
        if rand::thread_rng().gen::<f64>() < 0.3 {
            m.effets.push(Effet { genre: "obus".into(), case: cible, rayon: 0 });
        }
    }
}

fn missions(m: &mut Monde, dt: f64, rng: &mut impl Rng) {
    let ids: Vec<u32> = m.missions.keys().copied().collect();
    for id in ids {
        let mi = m.missions.get_mut(&id).unwrap();
        mi.progres += dt / mi.duree.max(1.0);
        if mi.progres < 1.0 {
            continue;
        }
        if mi.retour {
            let mi = m.missions.remove(&id).unwrap();
            let base_ok = m.cases[mi.base].proprio == Some(mi.proprio) && m.cases[mi.base].bat.as_deref() == Some("aeroport");
            let base = if base_ok {
                Some(mi.base)
            } else {
                (0..m.cases.len()).find(|&i| m.cases[i].proprio == Some(mi.proprio) && m.cases[i].bat.as_deref() == Some("aeroport"))
            };
            match base {
                Some(b) => deposer_unites(m, mi.proprio, b, &mi.unites),
                None => m.evenement(Some(mi.proprio), "alerte", "Plus aucune base aérienne : l'escadre est perdue.".into(), None),
            }
            continue;
        }
        // ── Arrivee sur la cible ──
        let mi = m.missions.get(&id).unwrap().clone();
        let pid = mi.proprio;
        let cible = mi.cible;
        let proprio_cible = m.cases[cible].proprio;
        let ennemis: Vec<u32> = m
            .armees
            .values()
            .filter(|x| x.case == cible && est_combattante(x) && hostile(m, pid, x.proprio))
            .map(|x| x.id)
            .collect();
        let cible_valide = !ennemis.is_empty() || proprio_cible.map(|o| hostile(m, pid, o)).unwrap_or(false);
        if !cible_valide {
            let mm = m.missions.get_mut(&id).unwrap();
            mm.retour = true;
            mm.progres = 0.0;
            m.evenement(Some(pid), "alerte", "Mission annulée : la cible n'est plus hostile.".into(), Some(cible));
            continue;
        }

        // Defense antiaerienne
        let mut aa = 0.0;
        for v in m.rayon(cible, 2) {
            let c = &m.cases[v];
            if c.bat.as_deref() == Some("defense_aa") && c.proprio.map(|o| hostile(m, pid, o)).unwrap_or(false) && (c.irradiee as f64) <= m.temps {
                aa += 25.0 * c.niv as f64;
            }
        }
        for eid in &ennemis {
            for (t, n) in &m.armees[eid].unites {
                if let Some(u) = unite(t) {
                    aa += u.att_air * *n as f64;
                }
            }
        }
        // Chasseurs ennemis en alerte dans un rayon de 4 cases
        let intercepteurs: Vec<u32> = m
            .armees
            .values()
            .filter(|x| domaine(x) == DOM_AIR && hostile(m, pid, x.proprio) && m.distance(x.case, cible) <= 4)
            .map(|x| x.id)
            .collect();
        let mut chasse_def = 0.0;
        for iid in &intercepteurs {
            for (t, n) in &m.armees[iid].unites {
                if let Some(u) = unite(t) {
                    chasse_def += u.att_air * *n as f64 * 0.8;
                }
            }
        }
        // Chasseurs du materiel de la nation visee (une part en alerte).
        if let Some(o) = proprio_cible {
            if let Some(po) = m.pays.get(&o) {
                for (t, n) in &po.materiel {
                    if let Some(u) = unite(t).filter(|u| u.domaine == DOM_AIR) {
                        chasse_def += u.att_air * *n as f64 * 0.3;
                    }
                }
            }
        }
        let mut escorte = 0.0;
        for (t, n) in &mi.unites {
            if let Some(u) = unite(t) {
                escorte += u.att_air * *n as f64;
            }
        }
        // L'escorte engage d'abord la chasse ennemie
        if chasse_def > 0.0 && escorte > 0.0 {
            blesser_armees(m, &intercepteurs, escorte * 1.2);
        }
        let menace = aa + (chasse_def - escorte * 0.5).max(0.0);
        let mut unites = mi.unites.clone();
        let mut blessures = BTreeMap::new();
        let (perdus, _) = blesser(&mut unites, &mut blessures, menace * 1.5 * (0.7 + rng.gen::<f64>() * 0.6));

        // Frappe
        let mut feu_sol = 0.0;
        let mut feu_mer = 0.0;
        if let Some(p) = m.pays.get(&pid) {
            for (t, n) in &unites {
                if let Some(u) = unite(t) {
                    feu_sol += u.att_sol * *n as f64 * mod_attaque(p, u);
                    feu_mer += u.att_mer * *n as f64 * mod_attaque(p, u);
                }
            }
        }
        let mut detruits = 0.0;
        let bat_touche = ennemis.is_empty() && m.cases[cible].bat.is_some();
        if !ennemis.is_empty() {
            let (t, s, _, _) = composition(m, &ennemis);
            let tot = (t + s).max(1.0);
            let (tu, pu) = blesser_armees(m, &ennemis, (feu_sol * t / tot + feu_mer * s / tot) * 3.0);
            detruits = tu;
            if let Some(p) = m.pays.get_mut(&pid) {
                p.stats.unites_detruites += pu;
            }
        } else {
            endommager_batiment(m, cible, feu_sol * 1.2);
        }
        // Les bombes tuent aussi des soldats de la nation visee.
        if let Some(o) = proprio_cible {
            if let Some(po) = m.pays.get_mut(&o) {
                let k = (feu_sol * 0.4).min(po.troupes);
                po.troupes -= k;
                po.pop = (po.pop - k / 1000.0).max(0.0);
                po.deuil += k;
                detruits += k.round();
            }
        }
        m.armees.retain(|_, a| !a.unites.is_empty());
        m.effets.push(Effet { genre: "frappe".into(), case: cible, rayon: 0 });
        let zone = m.rayon(cible, 1);
        crate::routes::frapper(m, &zone);

        let nom_att = m.nom_pays(pid);
        m.evenement(
            Some(pid),
            "militaire",
            if bat_touche {
                format!("Frappe aérienne menée : infrastructures ennemies bombardées, {} appareils perdus.", perdus)
            } else {
                format!("Frappe aérienne menée : {} unités ennemies détruites, {} appareils perdus.", detruits, perdus)
            },
            Some(cible),
        );
        if let Some(o) = proprio_cible {
            if o != pid {
                m.attaque(o, format!("Raid aérien de {} ! {} appareils abattus.", nom_att, perdus), Some(cible));
            }
        }
        if unites.is_empty() {
            m.missions.remove(&id);
        } else {
            let mm = m.missions.get_mut(&id).unwrap();
            mm.unites = unites;
            mm.retour = true;
            mm.progres = 0.0;
        }
    }
}

fn missiles(m: &mut Monde, dt: f64, rng: &mut impl Rng) {
    let ids: Vec<u32> = m.missiles.keys().copied().collect();
    for id in ids {
        let mv = m.missiles.get_mut(&id).unwrap();
        mv.progres += dt / mv.duree.max(1.0);
        // Vu des le tir par satellite, sinon en cours de vol.
        if !mv.vu {
            let (cible, de, p, reste) = (mv.cible, mv.proprio, mv.progres, (1.0 - mv.progres) * mv.duree);
            if let Some(o) = m.cases[cible].proprio.filter(|&o| p < 1.0 && p >= crate::satellites::detection(m, o)) {
                let nom = m.nom_pays(de);
                m.attaque(o, format!("Missile entrant tiré par {} ! Impact dans {} s.", nom, reste.round()), Some(cible));
                m.missiles.get_mut(&id).unwrap().vu = true;
            }
        }
        let mv = m.missiles.get_mut(&id).unwrap();
        if mv.progres < 1.0 {
            continue;
        }
        let mv = m.missiles.remove(&id).unwrap();
        let pid = mv.proprio;
        let cible = mv.cible;
        let nucleaire = mv.genre == "missile_nucleaire" || mv.ogive == "nucleaire";
        let defenseur = m.cases[cible].proprio;
        if mv.genre == "bombe_trou_noir" || mv.genre == "bombe_antimatiere" || mv.genre == "generateur_point_zero" {
            frappe_speciale(m, pid, &mv.genre, cible);
            continue;
        }

        if defenseur.is_none() {
            if let Some(f) = crate::marine::flotte_ennemie(m, pid, cible) {
                m.effets.push(Effet { genre: "bombardement".into(), case: cible, rayon: 0 });
                crate::marine::missile(m, pid, f, &mv.genre, rng);
                continue;
            }
        }
        let nom_att = m.nom_pays(pid);
        let nom_u = unite(&mv.genre).map(|u| u.nom).unwrap_or("Missile");
        // Intercepteurs en stock du defenseur (Patriot, S-400, THAAD...).
        if let Some(d) = defenseur {
            if let Some(par) = crate::missiles::intercepter(m, pid, d, &mv.genre, cible, rng) {
                m.effets.push(Effet { genre: "interception".into(), case: cible, rayon: 0 });
                m.evenement(Some(pid), "alerte", format!("{} abattu par un {} adverse.", nom_u, par), Some(cible));
                m.evenement(Some(d), "victoire", format!("{} de {} abattu par votre {} !", nom_u, nom_att, par), Some(cible));
                if nucleaire {
                    m.evenement(None, "nucleaire", format!("Un missile nucléaire de {} a été intercepté en vol.", nom_att), Some(cible));
                }
                continue;
            }
        }
        // Puis les anciennes defenses : batteries sol-air du defenseur et de son bloc.
        let mut niveaux = 0.0;
        let mut bouclier = false;
        if let Some(d) = defenseur {
            for v in m.rayon(cible, 3) {
                let c = &m.cases[v];
                if c.bat.as_deref() == Some("defense_aa") && (c.irradiee as f64) <= m.temps {
                    if let Some(o) = c.proprio {
                        if o == d || m.meme_bloc(o, d) {
                            niveaux += c.niv as f64;
                            if m.pays.get(&o).map(|p| p.a("mil_bouclier")).unwrap_or(false) {
                                bouclier = true;
                            }
                        }
                    }
                }
            }
        }
        let chance = if nucleaire {
            if bouclier { (0.1 * niveaux).min(0.6) } else { 0.0 }
        } else {
            (0.08 * niveaux * if bouclier { 1.5 } else { 1.0 }).min(0.75)
        };
        // Radars et boucliers fabriques par le defenseur.
        let chance = (chance + defenseur.and_then(|d| m.pays.get(&d)).map(|p| fab::effet(&p.stock, "interception")).unwrap_or(0.0)).min(0.9)
            * crate::missiles::facteur_ancienne_defense(&mv.genre);
        if rng.gen::<f64>() < chance {
            m.effets.push(Effet { genre: "interception".into(), case: cible, rayon: 0 });
            m.evenement(Some(pid), "alerte", format!("{} intercepté par la défense adverse.", nom_u), Some(cible));
            if let Some(d) = defenseur {
                m.evenement(Some(d), "victoire", format!("{} de {} intercepté !", nom_u, nom_att), Some(cible));
            }
            if nucleaire {
                m.evenement(None, "nucleaire", format!("Un missile nucléaire de {} a été intercepté en vol.", nom_att), Some(cible));
            }
            continue;
        }

        let Some(u) = unite(&mv.genre) else { continue };
        if nucleaire {
            // Puissance proportionnelle a la matiere fissile embarquee (le
            // plutonium rend 1,5 fois plus que l'uranium enrichi), avec
            // jusqu'a +30 % si on double les explosifs de mise a feu.
            let kg = if mv.matiere > 0.0 { mv.matiere } else { 20.0 };
            let rend = puissance_nucleaire(&mv.fissile, kg, mv.explosifs);
            let k = rend / 20.0;
            // Pas de plafond : une charge assez grosse couvre toute la carte.
            let rayon = ((rayon_nucleaire(rend) as f64 * m.echelle()).round() as i64).clamp(1, m.largeur.max(m.hauteur) as i64);
            let coeur = ((rayon + 1) / 2).max(1);
            let zone: Vec<(usize, f64)> = m
                .rayon(cible, rayon)
                .into_iter()
                .map(|v| (v, if m.distance(cible, v) <= coeur { 0.9 } else { 0.35 } * k.sqrt().min(1.5)))
                .collect();
            let morts = pertes_frappe(m, &zone);
            for &(v, _) in &zone {
                let au_coeur = m.distance(cible, v) <= coeur;
                let facteur = if au_coeur { 1.0 } else { 0.45 };
                let victimes: Vec<u32> = m.armees.values().filter(|a| a.case == v && a.proprio != pid).map(|a| a.id).collect();
                let (_, pu) = blesser_armees(m, &victimes, u.att_sol * facteur * k);
                if let Some(p) = m.pays.get_mut(&pid) {
                    p.stats.unites_detruites += pu;
                }
                if m.cases[v].proprio.is_some() {
                    reduire_batiment(m, v, if au_coeur { 10 } else { (1.0 + rend / 15.0).min(10.0).round() as u8 });
                }
                // Le coeur de l'explosion est rase : la terre redevient neutre.
                if au_coeur {
                    if let Some(o) = m.cases[v].proprio {
                        if m.cases[v].bat.as_deref() == Some("capitale") {
                            m.cases[v].bat = None;
                            m.cases[v].niv = 0;
                        }
                        m.cases[v].proprio = None;
                        if let Some(p) = m.pays.get_mut(&o) {
                            p.chantiers.retain(|c| c.case != v);
                            p.productions.retain(|c| c.case != v);
                        }
                    }
                    m.armees.retain(|_, a| a.case != v);
                }
                m.cases[v].irradiee = (m.temps + if au_coeur { 1800.0 } else { 900.0 } * k.sqrt().clamp(0.5, 4.0)) as f32;
                m.toucher(v);
            }
            // Les capitales rasees se replient ailleurs.
            let sans_capitale: Vec<u32> = m
                .pays
                .values()
                .filter(|p| !p.elimine && m.cases[p.capitale].proprio != Some(p.id))
                .map(|p| p.id)
                .collect();
            for o in sans_capitale {
                relocaliser_capitale(m, o);
            }
            if let Some(p) = m.pays.get_mut(&pid) {
                p.influence = (p.influence - 200.0).max(0.0);
                p.stats.frappes_nucleaires += 1;
            }
            m.effets.push(Effet { genre: "nucleaire".into(), case: cible, rayon: rayon as u32 });
            let cible_nom = defenseur.map(|d| m.nom_pays(d)).unwrap_or_else(|| "une zone neutre".into());
            m.evenement(
                None,
                "nucleaire",
                format!("FRAPPE NUCLÉAIRE : {} a frappé {} ({}, rayon {} cases) : {} milliers de morts.", nom_att, cible_nom, charge_texte(&mv.fissile, kg), rayon, morts.round()),
                Some(cible),
            );
        } else {
            // Classe du missile et ogive choisie (missiles.rs).
            let md = crate::missiles::def(&mv.genre);
            let lourd = md.map(|x| x.rayon >= 1.0).unwrap_or(false);
            let (mut rayon, mut niv) = (m.portee(md.map(|x| x.rayon).unwrap_or(0.34)), md.map(|x| x.degats_bat).unwrap_or(1));
            let mut dmg_voisins = if lourd { 0.3 } else { 0.15 };
            // (troupes sur la case visee, habitants de la case, autour)
            let (mut k_troupes, mut letal, mut letal_autour) = (1.0, 0.25, 0.08);
            let mut chance_lanceurs = 0.6;
            match mv.ogive.as_str() {
                "sous_munitions" => {
                    rayon += m.portee(0.67).max(1);
                    dmg_voisins = 0.7;
                    niv = niv.saturating_sub(1);
                    letal_autour = 0.12;
                    chance_lanceurs = 0.8;
                }
                "penetrante" => {
                    niv += 2;
                    k_troupes = 0.6;
                    letal = 0.15;
                    chance_lanceurs = 1.0;
                }
                "thermobarique" => {
                    k_troupes = 1.8;
                    letal = 0.45;
                }
                _ => {}
            }
            for v in m.rayon(cible, rayon) {
                let facteur = if v == cible { k_troupes } else { dmg_voisins };
                let victimes: Vec<u32> = m
                    .armees
                    .values()
                    .filter(|a| a.case == v && a.proprio != pid && !m.meme_bloc(pid, a.proprio))
                    .map(|a| a.id)
                    .collect();
                let (_, pu) = blesser_armees(m, &victimes, u.att_sol * facteur);
                if let Some(p) = m.pays.get_mut(&pid) {
                    p.stats.unites_detruites += pu;
                }
            }
            if niv > 0 && m.cases[cible].proprio.map(|o| o != pid).unwrap_or(false) {
                reduire_batiment(m, cible, niv);
            }
            // Soldats et habitants tues autour de l'impact.
            let zone: Vec<(usize, f64)> = m.rayon(cible, rayon).into_iter().map(|v| (v, if v == cible { letal } else { letal_autour })).collect();
            let morts = pertes_frappe(m, &zone);
            if let Some(d) = defenseur {
                if let Some(p) = m.pays.get_mut(&d) {
                    p.deuil += morts * 1000.0;
                }
            }
            let cases_zone: Vec<usize> = zone.iter().map(|z| z.0).collect();
            crate::missiles::frapper_lanceurs(m, &cases_zone, chance_lanceurs, rng);
            crate::routes::frapper(m, &cases_zone);
            // Missile antinavire sur une cote : un navire ennemi coule.
            if let Some(d) = defenseur {
                if let Some(navire) = crate::missiles::couler(m, pid, d, &mv.genre, cible, rng) {
                    m.evenement(Some(pid), "victoire", format!("{} : un navire ennemi ({}) coulé !", nom_u, navire.to_lowercase()), Some(cible));
                    m.evenement(Some(d), "alerte", format!("Votre {} a été coulé par un {} de {}.", navire.to_lowercase(), nom_u, nom_att), Some(cible));
                }
            }
            m.effets.push(Effet { genre: if lourd { "balistique" } else { "explosion" }.into(), case: cible, rayon: rayon as u32 });
            m.evenement(Some(pid), "militaire", format!("{} : impact confirmé.", nom_u), Some(cible));
            if let Some(d) = defenseur {
                if d != pid {
                    m.attaque(d, format!("{} de {} a frappé votre territoire !", nom_u, nom_att), Some(cible));
                }
            }
        }
        m.armees.retain(|_, a| !a.unites.is_empty());
    }
}

// ══════════════════════════════════════════════════════════════════
// Commandes des joueurs
// ══════════════════════════════════════════════════════════════════
pub struct Joueur<'a> {
    pub user_id: i64,
    pub nom: &'a str,
    pub admin: bool,
    /// Uniquement en mode "dev" (jamais avec l'authentification VEX) :
    /// autorise la commande de test `dev_tout`.
    pub triche: bool,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}
fn u(v: &Value, k: &str) -> Option<u64> {
    v.get(k).and_then(|x| x.as_u64())
}

pub fn pays_du_joueur(m: &Monde, user_id: i64) -> Option<u32> {
    m.pays.values().find(|p| p.user_id == user_id).map(|p| p.id)
}

fn couleur_valide(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

pub fn texte_propre(t: &str, max: usize) -> String {
    t.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

pub fn commande(m: &mut Monde, j: &Joueur, cmd: &Value, regles: &Regles) -> Result<String, String> {
    let action = s(cmd, "action");
    let maint = maintenant();

    // ── Actions sans pays ──
    match action {
        "rejoindre" => return rejoindre(m, j, cmd, regles),
        "admin_annonce" if j.admin => {
            let t = texte_propre(s(cmd, "texte"), 300);
            if t.is_empty() {
                return Err("Annonce vide.".into());
            }
            m.evenement(None, "annonce", t, None);
            return Ok("Annonce publiée.".into());
        }
        "admin_donner" if j.admin => {
            let cible = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            let p = m.pays.get_mut(&cible).ok_or("Pays introuvable.")?;
            if let Some(r) = cmd.get("res").and_then(|v| v.as_array()) {
                for (i, v) in r.iter().enumerate().take(NB_RES) {
                    p.res[i] = (p.res[i] + v.as_f64().unwrap_or(0.0)).max(0.0);
                }
            }
            if let Some(t) = cmd.get("troupes").and_then(|v| v.as_f64()) {
                p.troupes = (p.troupes + t).max(0.0);
            }
            if let Some(n) = cmd.get("elements").and_then(|v| v.as_f64()) {
                for e in fab::ELEMENTS.iter() {
                    fab::ajouter(&mut p.stock, e.id, n);
                }
            }
            // Un element ou un produit precis.
            let objet = s(cmd, "objet");
            if !objet.is_empty() {
                if fab::element(objet).is_none() && fab::produit(objet).is_none() {
                    return Err("Objet inconnu.".into());
                }
                let n = cmd.get("qte").and_then(|v| v.as_f64()).unwrap_or(1.0);
                fab::ajouter(&mut p.stock, objet, n);
            }
            if cmd.get("techs").and_then(|v| v.as_bool()).unwrap_or(false) {
                p.techs = TECHS.iter().map(|t| t.id.to_string()).collect();
                p.amelio = AMELIORATIONS.iter().map(|a| (a.id.to_string(), a.max)).collect();
            }
            // Unites livrees a la capitale (missiles et avions compris).
            let unite_id = s(cmd, "unite");
            if !unite_id.is_empty() {
                unite(unite_id).ok_or("Unité inconnue.")?;
                let n = u(cmd, "unites_qte").unwrap_or(1).clamp(1, 1000) as u32;
                let cap = p.capitale;
                let mut lot = BTreeMap::new();
                lot.insert(unite_id.to_string(), n);
                deposer_unites(m, cible, cap, &lot);
            }
            let p = m.pays.get(&cible).unwrap();
            let nom = p.nom.clone();
            return Ok(format!("Ressources envoyées à {}.", nom));
        }
        "admin_protection" if j.admin => {
            let cible = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            let minutes = cmd.get("minutes").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 10_000.0);
            let p = m.pays.get_mut(&cible).ok_or("Pays introuvable.")?;
            p.protection = if minutes > 0.0 { maint + (minutes * 60.0) as i64 } else { 0 };
            return Ok(if minutes > 0.0 { format!("{} protégé {} min.", p.nom, minutes) } else { format!("Protection de {} levée.", p.nom) });
        }
        "admin_paix_mondiale" if j.admin => {
            let mut n = 0;
            for r in m.relations.values_mut() {
                if r.etat == Etat::Guerre {
                    r.etat = Etat::Paix;
                    r.depuis = maint;
                    n += 1;
                }
            }
            m.attaques.retain(|_, a| a.cible.is_none());
            for a in m.armees.values_mut() {
                a.assaut = None;
                a.bombarde = None;
            }
            m.evenement(None, "annonce", "L'administration impose la paix mondiale : toutes les guerres s'arrêtent.".into(), None);
            return Ok(format!("{} guerre(s) arrêtée(s).", n));
        }
        "admin_nouvelle_carte" if j.admin => {
            let graine = rand::thread_rng().gen_range(1..u32::MAX as u64);
            let (l, h) = (m.largeur, m.hauteur);
            // Les trous noirs sont eternels : ils survivent au nouveau monde,
            // au meme endroit et a la meme taille.
            let trous = std::mem::take(&mut m.trous_noirs);
            // Largeur choisie par l'admin (sinon : celle de config.json).
            let largeur = u(cmd, "largeur").map(|x| (x as usize).clamp(60, 3000)).unwrap_or(regles.largeur_monde);
            *m = if regles.monde_reel { Monde::generer_monde_reel(largeur, graine) } else { Monde::generer(l, h, graine) };
            let n = m.cases.len();
            for t in trous.into_iter().filter(|t| t.case < n) {
                avaler(m, t.case, (t.rayon + 1e-9).floor() as i64);
                m.trous_noirs.push(t);
            }
            m.evenement(None, "annonce", "Nouveau monde : l'administration a généré une nouvelle carte. Fondez votre nation !".into(), None);
            return Ok(format!("Nouvelle carte générée (graine {}).", graine));
        }
        "admin_supprimer_pays" if j.admin => {
            let cible = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            if !m.pays.contains_key(&cible) {
                return Err("Pays introuvable.".into());
            }
            supprimer_pays(m, cible);
            return Ok("Pays supprimé.".into());
        }
        _ => {}
    }

    let pid = pays_du_joueur(m, j.user_id).ok_or("Vous n'avez pas encore de nation.")?;
    if let Some(p) = m.pays.get_mut(&pid) {
        p.actif = maint;
    }
    if action == "refonder" {
        if !m.pays[&pid].elimine {
            return Err("Votre nation existe encore.".into());
        }
        if m.monde_reel {
            let k = u(cmd, "pays_reel").filter(|&k| k >= 1 && k <= 255 && m.pays_reel_jouable(k as u8)).ok_or("Choisissez un pays (les pays de moins de 10 cases ne sont pas jouables).")? as u8;
            installer_pays_reel(m, pid, k, regles)?;
            let p = m.pays.get_mut(&pid).unwrap();
            p.nom = crate::monde::pays_reels()[k as usize - 1].nom.clone();
        } else {
            installer_pays(m, pid, regles)?;
        }
        let nom = m.nom_pays(pid);
        m.evenement(None, "diplomatie", format!("{} renaît de ses cendres.", nom), Some(m.pays[&pid].capitale));
        return Ok("Nation refondée.".into());
    }
    if action == "dev_tout" && j.triche {
        let p = m.pays.get_mut(&pid).unwrap();
        p.etape = crate::etapes::TOUT;
        p.techs = TECHS.iter().map(|t| t.id.to_string()).collect();
        p.amelio = AMELIORATIONS.iter().map(|a| (a.id.to_string(), a.max)).collect();
        p.recherche = None;
        p.file_recherche.clear();
        // Le maximum : de quoi tout construire, fabriquer et lancer.
        for r in p.res.iter_mut() {
            *r = r.max(10_000_000.0);
        }
        p.influence = p.influence.max(100_000.0);
        p.recherche_stock = p.recherche_stock.max(10_000_000.0);
        p.troupes = p.troupes.max(100_000.0);
        p.ur_enrichi = p.ur_enrichi.max(100_000.0);
        for e in fab::ELEMENTS.iter() {
            let manque = 100_000.0 - fab::qte(&p.stock, e.id);
            if manque > 0.0 {
                fab::ajouter(&mut p.stock, e.id, manque);
            }
        }
        for o in fab::tous_produits() {
            let manque = 1_000.0 - fab::qte(&p.stock, o.id);
            if manque > 0.0 {
                fab::ajouter(&mut p.stock, o.id, manque);
            }
        }
        return Ok("[dev] Le maximum : toutes les technologies, ressources, éléments et produits.".into());
    }
    if m.pays[&pid].elimine && action != "chat" {
        return Err("Votre nation a été anéantie : refondez-la pour rejouer.".into());
    }
    let b = bilans(m).remove(&pid).unwrap_or_default();

    match action {
        // ── Construction ──
        "construire" => {
            let i = u(cmd, "case").ok_or("Case manquante.")? as usize;
            let id = s(cmd, "bat");
            let d = bat(id).filter(|d| d.constructible).ok_or("Bâtiment inconnu.")?;
            let c = m.cases.get(i).ok_or("Case invalide.")?;
            if c.proprio != Some(pid) {
                return Err("Cette province ne vous appartient pas.".into());
            }
            if !est_terre(c.terrain) {
                return Err("Impossible de bâtir en mer.".into());
            }
            // Pentes trop fortes. Les plateaux et terrains vallonnes (collines)
            // restent constructibles.
            if c.terrain == T_MONTAGNE {
                return Err("Impossible de bâtir en montagne : la pente est trop forte. Les collines et les plateaux sont constructibles.".into());
            }
            if c.bat.is_some() {
                return Err("Il y a déjà un bâtiment ici (améliorez-le ou démolissez-le).".into());
            }
            if (c.irradiee as f64) > m.temps {
                return Err("Zone irradiée : construction impossible.".into());
            }
            let p = &m.pays[&pid];
            if !d.tech.is_empty() && !p.a(d.tech) {
                return Err(format!("Technologie requise : {}.", tech(d.tech).map(|t| t.nom).unwrap_or(d.tech)));
            }
            if d.depot != D_AUCUN && c.depot != d.depot {
                return Err(format!("Nécessite : {}.", DEPOTS[d.depot as usize].nom));
            }
            if d.cote && !m.est_cote(i) {
                return Err("Doit être construit sur une côte.".into());
            }
            if p.chantiers.iter().any(|x| x.case == i) {
                return Err("Un chantier est déjà en cours ici.".into());
            }
            if p.chantiers.len() >= 500 {
                return Err("Trop de chantiers en cours (500).".into());
            }
            let cout = cout_batiment(p, d, 1);
            if !peut_payer(p, &cout) {
                return Err(manque(&cout, p));
            }
            if !d.produit.is_empty() && fab::qte(&p.stock, d.produit) < 1.0 {
                return Err(format!("Il faut un(e) {} fabriqué(e) (Fabrication).", fab::nom_objet(d.produit).to_lowercase()));
            }
            let t = temps_batiment(d, 1);
            let cid = m.nouvel_id();
            let p = m.pays.get_mut(&pid).unwrap();
            payer(p, &cout);
            if !d.produit.is_empty() {
                fab::ajouter(&mut p.stock, d.produit, -1.0);
            }
            p.chantiers.push(Chantier { id: cid, case: i, bat: id.into(), niv: 1, reste: t, total: t, });
            Ok(format!("Chantier lancé : {}.", d.nom))
        }
        "ameliorer" => {
            let i = u(cmd, "case").ok_or("Case manquante.")? as usize;
            let c = m.cases.get(i).ok_or("Case invalide.")?;
            if c.proprio != Some(pid) {
                return Err("Cette province ne vous appartient pas.".into());
            }
            let id = c.bat.clone().ok_or("Aucun bâtiment à améliorer.")?;
            let d = bat(&id).ok_or("Bâtiment inconnu.")?;
            if (c.irradiee as f64) > m.temps {
                return Err("Zone irradiée.".into());
            }
            let p = &m.pays[&pid];
            if c.niv >= niveau_max(p) {
                return Err("Niveau maximal atteint.".into());
            }
            if p.chantiers.iter().any(|x| x.case == i) {
                return Err("Un chantier est déjà en cours ici.".into());
            }
            if p.chantiers.len() >= 500 {
                return Err("Trop de chantiers en cours (500).".into());
            }
            let niv = c.niv + 1;
            let cout = cout_batiment(p, d, niv);
            if !peut_payer(p, &cout) {
                return Err(manque(&cout, p));
            }
            if !d.produit.is_empty() && fab::qte(&p.stock, d.produit) < 1.0 {
                return Err(format!("Chaque niveau consomme un(e) {} fabriqué(e).", fab::nom_objet(d.produit).to_lowercase()));
            }
            let t = temps_batiment(d, niv);
            let cid = m.nouvel_id();
            let p = m.pays.get_mut(&pid).unwrap();
            payer(p, &cout);
            if !d.produit.is_empty() {
                fab::ajouter(&mut p.stock, d.produit, -1.0);
            }
            p.chantiers.push(Chantier { id: cid, case: i, bat: id.to_string(), niv, reste: t, total: t });
            Ok(format!("Amélioration lancée : {} niveau {}.", d.nom, niv))
        }
        "demolir" => {
            let i = u(cmd, "case").ok_or("Case manquante.")? as usize;
            let c = m.cases.get(i).ok_or("Case invalide.")?;
            if c.proprio != Some(pid) {
                return Err("Cette province ne vous appartient pas.".into());
            }
            if c.bat.as_deref() == Some("capitale") {
                return Err("On ne démolit pas sa capitale.".into());
            }
            if c.bat.is_none() {
                return Err("Rien à démolir.".into());
            }
            m.cases[i].bat = None;
            m.cases[i].niv = 0;
            m.toucher(i);
            let p = m.pays.get_mut(&pid).unwrap();
            p.productions.retain(|x| x.case != i);
            p.chantiers.retain(|x| x.case != i);
            Ok("Bâtiment démoli.".into())
        }
        "annuler_chantier" => {
            let id = u(cmd, "id").ok_or("Chantier manquant.")? as u32;
            let p = m.pays.get(&pid).unwrap();
            let pos = p.chantiers.iter().position(|c| c.id == id).ok_or("Chantier introuvable.")?;
            let c = p.chantiers[pos].clone();
            let cout = bat(&c.bat).map(|d| cout_base(p, d, c.niv)).unwrap_or([0.0; NB_RES]);
            let p = m.pays.get_mut(&pid).unwrap();
            p.chantiers.remove(pos);
            rembourser(p, &cout, 0.5);
            Ok("Chantier annulé (50 % remboursés).".into())
        }
        // ── Troupes (facon OpenFront) : clic droit sur une case ──
        "etendre" | "annexer" => {
            let i = u(cmd, "case").ok_or("Case manquante.")? as usize;
            let ratio = cmd.get("ratio").and_then(|v| v.as_f64()).unwrap_or(0.3);
            front::etendre(m, pid, i, ratio, maint)
        }
        "rappeler" => {
            let id = u(cmd, "id").ok_or("Offensive manquante.")? as u32;
            front::rappeler(m, pid, id)
        }
        // ── Batailles (bataille.rs) ──
        "front" => crate::bataille::ordre(m, pid, cmd),
        // ── Entrainement et unites specialisees (entrainement.rs) ──
        "entrainement" => {
            let k = u(cmd, "programme").unwrap_or(0).min(crate::entrainement::PROGRAMMES.len() as u64 - 1) as u8;
            m.pays.get_mut(&pid).unwrap().entrainement = k;
            Ok(if k == 0 { "Programme d'entraînement arrêté.".into() } else { format!("Programme d'entraînement {} lancé.", crate::entrainement::PROGRAMMES[k as usize].0.to_lowercase()) })
        }
        "former_qualif" => crate::entrainement::former(m, pid, s(cmd, "qualif"), cmd.get("n").and_then(|v| v.as_f64()).unwrap_or(0.0)),
        "parachuter" => {
            let i = u(cmd, "case").ok_or("Case manquante.")? as usize;
            crate::entrainement::parachuter(m, pid, i, cmd.get("n").and_then(|v| v.as_f64()).unwrap_or(0.0), maint)
        }
        "defense_part" => {
            let part = cmd.get("part").and_then(|v| v.as_f64()).filter(|x| x.is_finite()).ok_or("Part invalide.")?;
            let part = (part.clamp(0.0, 1.0) * 100.0).round() / 100.0;
            m.pays.get_mut(&pid).unwrap().part_defense = part;
            Ok(format!("Défense automatique : {} % de la réserve part défendre les fronts.", (part * 100.0).round()))
        }
        "ordre_revolte" => {
            let id = u(cmd, "revolte").ok_or("Révolte manquante.")? as u32;
            demo::ordre_revolte(m, pid, id, cmd.get("op").and_then(|v| v.as_str()).unwrap_or(""), cmd.get("n").and_then(|v| v.as_f64()).unwrap_or(0.0))
        }
        // ── Population, armee de citoyens, revoltes ──
        "recruter" => front::recruter(m, pid, &b, cmd.get("n").and_then(|v| v.as_f64()).unwrap_or(0.0)),
        "demobiliser" => {
            let p = m.pays.get_mut(&pid).unwrap();
            let n = cmd.get("n").and_then(|v| v.as_f64()).unwrap_or(0.0).floor().min(p.troupes.floor());
            if n < 1.0 {
                return Err("Aucun soldat à démobiliser.".into());
            }
            p.troupes -= n;
            Ok(format!("{} soldats rendus à la vie civile.", n))
        }
        "recrutement_auto" => {
            let actif = cmd.get("actif").and_then(|v| v.as_bool()).unwrap_or(true);
            m.pays.get_mut(&pid).unwrap().recrut_auto = actif;
            Ok(if actif { "Recrutement automatique activé (parmi les sans-emploi)." } else { "Recrutement automatique arrêté." }.into())
        }
        "tva" => {
            let t = cmd.get("taux").and_then(|v| v.as_f64()).unwrap_or(0.2);
            if !t.is_finite() {
                return Err("Taux invalide.".into());
            }
            let t = (t.clamp(0.0, demo::TVA_MAX) * 100.0).round() / 100.0;
            m.pays.get_mut(&pid).unwrap().tva = t;
            Ok(format!("TVA fixée à {} %.", (t * 100.0).round()))
        }
        "natalite" => {
            let prime = cmd.get("prime").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if !prime.is_finite() {
                return Err("Prime invalide.".into());
            }
            let prime = prime.clamp(0.0, demo::PRIME_MAX).round();
            m.pays.get_mut(&pid).unwrap().prime_natalite = prime;
            Ok(if prime > 0.0 { format!("Campagne de natalité : {} crédits par naissance.", prime) } else { "Campagne de natalité arrêtée.".into() })
        }
        "reprimer" => {
            let id = u(cmd, "revolte").ok_or("Révolte manquante.")? as u32;
            let n = cmd.get("troupes").and_then(|v| v.as_f64()).unwrap_or(0.0);
            demo::reprimer(m, pid, id, n)
        }

        // ── Fabrication ──
        "raffiner" | "fabriquer" => commander_fabrication(m, pid, &b, action, cmd),
        "annuler_fabrication" => {
            let id = u(cmd, "id").ok_or("Commande manquante.")? as u32;
            let p = m.pays.get_mut(&pid).unwrap();
            let pos = p.fabrications.iter().position(|f| f.id == id).ok_or("Commande introuvable.")?;
            let f = p.fabrications.remove(pos);
            if f.paye {
                for (objet, q) in entrees_fabrication(&f.atelier, &f.objet, f.qte) {
                    fab::retirer(p, &objet, -q);
                }
            }
            Ok("Ligne arrêtée, matières rendues.".into())
        }
        // Reglage d'une ligne : automatique ou non, stock vise, taille du lot.
        "regler_fabrication" => {
            let id = u(cmd, "id").ok_or("Ligne manquante.")? as u32;
            let p = m.pays.get_mut(&pid).unwrap();
            let pos = p.fabrications.iter().position(|f| f.id == id).ok_or("Ligne introuvable.")?;
            if let Some(a) = cmd.get("auto").and_then(|v| v.as_bool()) {
                p.fabrications[pos].auto = a;
            }
            if let Some(c) = cmd.get("cible").and_then(|v| v.as_f64()) {
                p.fabrications[pos].cible = c.clamp(0.0, 1e7);
            }
            if let Some(q) = u(cmd, "qte") {
                let q = q.clamp(1, 1000) as u32;
                let f = p.fabrications[pos].clone();
                if q != f.qte {
                    // Le lot change : on rend les matieres deja prelevees, la
                    // ligne reprendra les nouvelles quantites.
                    if f.paye {
                        for (objet, n) in entrees_fabrication(&f.atelier, &f.objet, f.qte) {
                            fab::retirer(p, &objet, -n);
                        }
                    }
                    let unite = f.total / (f.qte.max(1) as f64).powf(0.75);
                    let l = &mut p.fabrications[pos];
                    l.qte = q;
                    l.total = duree_lot(unite, q);
                    l.reste = l.total;
                    l.paye = false;
                    if !l.auto {
                        // Une commande simple doit pouvoir payer tout de suite.
                        let entrees = entrees_fabrication(&l.atelier, &l.objet, q);
                        if entrees.iter().all(|(i, n)| fab::possede(p, i) + 1e-9 >= *n) {
                            for (i, n) in &entrees {
                                fab::retirer(p, i, *n);
                            }
                            p.fabrications[pos].paye = true;
                        } else {
                            p.fabrications[pos].auto = true;
                        }
                    }
                }
            }
            Ok("Ligne réglée.".into())
        }
        "vendre_objet" => {
            let objet = s(cmd, "objet");
            let q = cmd.get("qte").and_then(|v| v.as_f64()).unwrap_or(1.0).floor();
            if !(q >= 1.0) {
                return Err("Quantité invalide.".into());
            }
            let p = m.pays.get_mut(&pid).unwrap();
            if fab::qte(&p.stock, objet) + 1e-9 < q {
                return Err("Vous n'en avez pas assez.".into());
            }
            // Chaque unite vendue fait baisser le cours de 0,3 % (plancher 30 %).
            let cours = m.cours.get(objet).copied().unwrap_or(1.0);
            let apres = (cours * 0.997f64.powf(q)).max(0.3);
            let gain = (fab::prix_objet(objet) * (cours + apres) / 2.0 * q).floor();
            let p = m.pays.get_mut(&pid).unwrap();
            fab::ajouter(&mut p.stock, objet, -q);
            p.res[CR] += gain;
            crate::strategie::compter(p, "commerce", gain);
            m.cours.insert(objet.to_string(), apres);
            Ok(format!("{} × {} vendus pour {} crédits.", q, fab::nom_objet(objet), gain))
        }
        "acheter_objet" => {
            let objet = s(cmd, "objet");
            if fab::element(objet).is_none() && fab::produit(objet).is_none() {
                return Err("Objet inconnu.".into());
            }
            let q = cmd.get("qte").and_then(|v| v.as_f64()).unwrap_or(1.0).floor().clamp(0.0, 1000.0);
            if q < 1.0 {
                return Err("Quantité invalide.".into());
            }
            // Achat : prix de reference x 1,5, et le cours monte de 0,3 % par unite.
            let cours = m.cours.get(objet).copied().unwrap_or(1.0);
            let apres = (cours * 1.003f64.powf(q)).min(4.0);
            let cout = (fab::prix_objet(objet) * 1.5 * (cours + apres) / 2.0 * q).ceil();
            let p = m.pays.get_mut(&pid).unwrap();
            if p.res[CR] + 1e-9 < cout {
                return Err(format!("Il faut {} crédits.", cout));
            }
            p.res[CR] -= cout;
            crate::strategie::compter(p, "commerce", cout);
            fab::ajouter(&mut p.stock, objet, q);
            m.cours.insert(objet.to_string(), apres);
            Ok(format!("{} × {} achetés pour {} crédits.", q, fab::nom_objet(objet), cout))
        }
        "fabriquer_chaine" => fabriquer_chaine(m, pid, &b, cmd),
        "arme_speciale" => arme_speciale(m, pid, cmd, regles),

        // ── Recherche ──
        "acheter_plan" => {
            let id = s(cmd, "plan");
            let nom = nom_recherche(id).ok_or("Plan inconnu.")?;
            let prix = prix_plan(&m.pays[&pid], id).ok_or("Vous avez déjà ce plan.")?;
            let p = m.pays.get_mut(&pid).unwrap();
            if p.res[CR] + 1e-9 < prix {
                return Err(format!("Il faut {} crédits.", prix));
            }
            p.res[CR] -= prix;
            match id.strip_prefix("am:") {
                Some(a) => *p.amelio.entry(a.to_string()).or_insert(0) += 1,
                None => p.techs.push(id.to_string()),
            }
            Ok(format!("Plan acheté : {}.", nom))
        }
        "rechercher" => {
            let t = s(cmd, "tech");
            let nom = nom_recherche(t).ok_or("Recherche inconnue.")?;
            let p = m.pays.get_mut(&pid).unwrap();
            if p.recherche.as_deref() == Some(t) || p.file_recherche.iter().any(|x| x == t) {
                return Err("Déjà en file d'attente.".into());
            }
            let cout = cout_recherche(p, t).ok_or(if t.starts_with("am:") { "Niveau maximal atteint." } else { "Déjà recherchée." })?;
            // Arbre : chaque prerequis doit etre connu, en cours, ou plus tot
            // dans la file.
            if t == TECH_FINALE {
                let manque = manque_finale(p);
                if !manque.is_empty() {
                    return Err(format!("{} exige d'avoir terminé tout l'arbre de recherche : il manque encore {} technologie(s) ({}{}).",
                        tech(t).map(|x| x.nom).unwrap_or(t), manque.len(), manque.iter().take(4).copied().collect::<Vec<_>>().join(", "), if manque.len() > 4 { "…" } else { "" }));
                }
            }
            if let Some(d) = tech(t) {
                let manque: Vec<&str> = d
                    .prereq
                    .iter()
                    .filter(|&&q| !p.a(q) && p.recherche.as_deref() != Some(q) && !p.file_recherche.iter().any(|x| x == q))
                    .map(|&q| tech(q).map(|x| x.nom).unwrap_or(q))
                    .collect();
                if !manque.is_empty() {
                    return Err(format!("Recherchez d'abord : {}.", manque.join(", ")));
                }
            }
            if p.recherche.is_none() {
                let pris = p.recherche_stock.min(cout);
                p.recherche_stock -= pris;
                p.recherche_prog = pris;
                p.recherche = Some(t.into());
                p.recherche_debut = maintenant();
                Ok(format!("Recherche lancée : {}.", nom))
            } else {
                if p.file_recherche.len() >= 8 {
                    return Err("File de recherche pleine.".into());
                }
                p.file_recherche.push(t.into());
                Ok(format!("{} ajoutée à la file.", nom))
            }
        }
        "annuler_recherche" => {
            let t = s(cmd, "tech");
            let p = m.pays.get_mut(&pid).unwrap();
            if p.recherche.as_deref() == Some(t) {
                p.recherche_stock += p.recherche_prog;
                p.recherche_prog = 0.0;
                p.recherche = None;
                Ok("Recherche suspendue, points conservés.".into())
            } else {
                p.file_recherche.retain(|x| x != t);
                Ok("Retirée de la file.".into())
            }
        }

        // ── Production militaire ──
        "produire" => {
            let i = u(cmd, "case").ok_or("Case manquante.")? as usize;
            let qte = u(cmd, "qte").unwrap_or(1).clamp(1, 50) as u32;
            let ud = unite(s(cmd, "unite")).ok_or("Unité inconnue.")?;
            let c = m.cases.get(i).ok_or("Case invalide.")?;
            if c.proprio != Some(pid) || c.bat.as_deref() != Some(ud.batiment) {
                return Err(format!("Il faut produire depuis : {}.", bat(ud.batiment).map(|d| d.nom).unwrap_or("?")));
            }
            let p = &m.pays[&pid];
            if !ud.tech.is_empty() && !p.a(ud.tech) {
                return Err(format!("Technologie requise : {}.", tech(ud.tech).map(|t| t.nom).unwrap_or("?")));
            }
            if p.productions.len() >= 20 {
                return Err("Trop de commandes en cours (20).".into());
            }
            let cout = cout_unite(p, ud, qte);
            if !peut_payer(p, &cout) {
                return Err(manque(&cout, p));
            }
            // Unite debloquee par une recette : un produit fabrique par unite.
            if !ud.produit.is_empty() && fab::qte(&p.stock, ud.produit) + 1e-9 < qte as f64 {
                return Err(format!("Il faut {} × {} (fabrication), vous en avez {}.", qte, fab::nom_objet(ud.produit), fab::qte(&p.stock, ud.produit).floor()));
            }
            let t = ud.temps * qte as f64;
            let cid = m.nouvel_id();
            let p = m.pays.get_mut(&pid).unwrap();
            payer(p, &cout);
            if !ud.produit.is_empty() {
                fab::ajouter(&mut p.stock, ud.produit, -(qte as f64));
            }
            p.productions.push(Production { id: cid, case: i, unite: ud.id.into(), qte, reste: t, total: t });
            Ok(format!("Commande passée : {} × {}.", qte, ud.nom))
        }
        "annuler_production" => {
            let id = u(cmd, "id").ok_or("Commande manquante.")? as u32;
            let p = m.pays.get(&pid).unwrap();
            let pos = p.productions.iter().position(|c| c.id == id).ok_or("Commande introuvable.")?;
            let pr = p.productions[pos].clone();
            let cout = unite(&pr.unite).map(|ud| cout_unite(p, ud, pr.qte)).unwrap_or([0.0; NB_RES]);
            let p = m.pays.get_mut(&pid).unwrap();
            p.productions.remove(pos);
            rembourser(p, &cout, 0.5);
            Ok("Commande annulée (50 % remboursés).".into())
        }

        // ── Armees ──
        "deplacer" => {
            let aid = u(cmd, "armee").ok_or("Armée manquante.")? as u32;
            let cible = u(cmd, "cible").ok_or("Destination manquante.")? as usize;
            if cible >= m.cases.len() {
                return Err("Destination invalide.".into());
            }
            let a = m.armees.get(&aid).filter(|a| a.proprio == pid).ok_or("Armée introuvable.")?;
            let dom = domaine(a);
            if dom == DOM_AIR || dom == DOM_MISSILE {
                return Err("Les avions et missiles restent à leur base : utilisez une mission ou un tir.".into());
            }
            let depart = a.case;
            let ch = chemin(m, pid, depart, cible, dom).ok_or(match dom {
                DOM_MER => "Aucune route maritime vers cette destination.",
                _ => "Aucun itinéraire : territoire étranger non en guerre, mer (sans opérations amphibies) ou trop loin.",
            })?;
            let n = ch.len();
            let a = m.armees.get_mut(&aid).unwrap();
            a.chemin = ch;
            a.assaut = None;
            a.progres = 0.0;
            Ok(format!("En route ({} cases).", n))
        }
        "arreter" => {
            let aid = u(cmd, "armee").ok_or("Armée manquante.")? as u32;
            let a = m.armees.get_mut(&aid).filter(|a| a.proprio == pid).ok_or("Armée introuvable.")?;
            a.chemin.clear();
            a.assaut = None;
            a.progres = 0.0;
            a.bombarde = None;
            Ok("Ordre annulé : l'armée tient sa position.".into())
        }
        "scinder" => {
            let aid = u(cmd, "armee").ok_or("Armée manquante.")? as u32;
            let parts = cmd.get("unites").and_then(|x| x.as_object()).ok_or("Composition manquante.")?;
            let a = m.armees.get(&aid).filter(|a| a.proprio == pid).ok_or("Armée introuvable.")?;
            if !a.chemin.is_empty() || a.assaut.is_some() {
                return Err("Arrêtez d'abord l'armée.".into());
            }
            let mut lot = BTreeMap::new();
            for (t, n) in parts {
                let n = n.as_u64().unwrap_or(0) as u32;
                if n == 0 {
                    continue;
                }
                let dispo = *a.unites.get(t).unwrap_or(&0);
                if n > dispo {
                    return Err("Pas assez d'unités.".into());
                }
                lot.insert(t.clone(), n);
            }
            if lot.is_empty() || total_unites(&lot) >= total_unites(&a.unites) {
                return Err("Choisissez une partie des unités seulement.".into());
            }
            let case = a.case;
            let a = m.armees.get_mut(&aid).unwrap();
            for (t, n) in &lot {
                *a.unites.get_mut(t).unwrap() -= n;
            }
            a.unites.retain(|_, n| *n > 0);
            let nid = m.nouvel_id();
            let nom = format!("{}e division", nid);
            m.armees.insert(nid, Armee {
                id: nid, proprio: pid, case, unites: lot, blessures: BTreeMap::new(),
                chemin: vec![], progres: 0.0, bombarde: None, assaut: None, nom,
            });
            Ok("Armée scindée.".into())
        }
        "fusionner" => {
            let aid = u(cmd, "armee").ok_or("Armée manquante.")? as u32;
            let avec = u(cmd, "avec").ok_or("Seconde armée manquante.")? as u32;
            let a = m.armees.get(&aid).filter(|a| a.proprio == pid).ok_or("Armée introuvable.")?;
            let b2 = m.armees.get(&avec).filter(|a| a.proprio == pid).ok_or("Armée introuvable.")?;
            if aid == avec || a.case != b2.case || domaine(a) != domaine(b2) {
                return Err("Les armées doivent être sur la même case et du même type.".into());
            }
            let b2 = m.armees.remove(&avec).unwrap();
            let a = m.armees.get_mut(&aid).unwrap();
            for (t, n) in b2.unites {
                *a.unites.entry(t).or_insert(0) += n;
            }
            Ok("Armées fusionnées.".into())
        }
        "renommer_armee" => {
            let aid = u(cmd, "armee").ok_or("Armée manquante.")? as u32;
            let nom = texte_propre(s(cmd, "nom"), 32);
            if nom.is_empty() {
                return Err("Nom vide.".into());
            }
            let a = m.armees.get_mut(&aid).filter(|a| a.proprio == pid).ok_or("Armée introuvable.")?;
            a.nom = nom;
            Ok("Armée renommée.".into())
        }
        "dissoudre" => {
            let aid = u(cmd, "armee").ok_or("Armée manquante.")? as u32;
            m.armees.get(&aid).filter(|a| a.proprio == pid).ok_or("Armée introuvable.")?;
            m.armees.remove(&aid);
            Ok("Armée démobilisée.".into())
        }
        "bombarder" => {
            let aid = u(cmd, "armee").ok_or("Armée manquante.")? as u32;
            let cible = u(cmd, "cible").map(|x| x as usize);
            let a = m.armees.get(&aid).filter(|a| a.proprio == pid).ok_or("Armée introuvable.")?;
            let Some(cible) = cible else {
                m.armees.get_mut(&aid).unwrap().bombarde = None;
                return Ok("Bombardement arrêté.".into());
            };
            if cible >= m.cases.len() {
                return Err("Cible invalide.".into());
            }
            let portee = a.unites.keys().filter_map(|t| unite(t)).filter(|u| u.domaine == DOM_TERRE || u.domaine == DOM_MER).map(|u| u.portee).fold(0.0, f64::max);
            if portee <= 0.0 {
                return Err("Aucune unité de bombardement (artillerie, destroyer, porte-avions).".into());
            }
            if m.distance(a.case, cible) as f64 > portee {
                return Err(format!("Cible hors de portée ({} cases max).", portee));
            }
            let ok = m.cases[cible].proprio.map(|o| hostile(m, pid, o)).unwrap_or(false)
                || m.armees.values().any(|x| x.case == cible && hostile(m, pid, x.proprio));
            if !ok {
                return Err("La cible doit appartenir à une nation en guerre avec vous.".into());
            }
            crate::equilibre::viser(m, pid, m.cases[cible].proprio, maint)?;
            m.armees.get_mut(&aid).unwrap().bombarde = Some(cible);
            Ok("Bombardement en cours.".into())
        }
        // Raid aerien : des avions du materiel decollent de la base aerienne
        // la plus proche de la cible.
        "mission" => {
            let cible = u(cmd, "cible").ok_or("Cible manquante.")? as usize;
            if cible >= m.cases.len() {
                return Err("Cible invalide.".into());
            }
            let ok = m.cases[cible].proprio.map(|o| hostile(m, pid, o)).unwrap_or(false);
            if !ok {
                return Err("La cible doit appartenir à une nation en guerre avec vous.".into());
            }
            crate::equilibre::viser(m, pid, m.cases[cible].proprio, maint)?;
            let (base, d) = crate::armee::base_proche(m, pid, "aeroport", cible).ok_or("Il faut une base aérienne.")?;
            let p = &m.pays[&pid];
            let mut lot: BTreeMap<String, u32> = BTreeMap::new();
            let demande = cmd.get("unites").and_then(|x| x.as_object());
            for (t, &n) in &p.materiel {
                let Some(ud) = unite(t) else { continue };
                if ud.domaine != DOM_AIR || m.portee(ud.portee) < d {
                    continue;
                }
                let voulu = match demande {
                    Some(o) => o.get(t).and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                    None => n,
                };
                let k = voulu.min(n);
                if k > 0 {
                    lot.insert(t.clone(), k);
                }
            }
            if lot.is_empty() {
                return Err(format!("Aucun avion capable d'atteindre la cible ({} cases de votre base aérienne la plus proche).", d));
            }
            let vitesse = lot.keys().filter_map(|t| unite(t)).map(|u| u.vitesse).fold(f64::MAX, f64::min) * m.echelle();
            let duree = ((d as f64).max(1.0) / vitesse * 60.0).max(4.0);
            let p = m.pays.get_mut(&pid).unwrap();
            for (t, n) in &lot {
                crate::armee::retirer(p, t, *n);
            }
            let n: u32 = lot.values().sum();
            let mid = m.nouvel_id();
            m.missions.insert(mid, Mission { id: mid, proprio: pid, unites: lot, base, cible, retour: false, progres: 0.0, duree });
            Ok(format!("{} avions en vol, impact dans {} s.", n, (duree / regles.vitesse).round()))
        }
        "missile" => {
            let genre = s(cmd, "genre").to_string();
            let cible = u(cmd, "cible").ok_or("Cible manquante.")? as usize;
            if cible >= m.cases.len() {
                return Err("Cible invalide.".into());
            }
            let ud = unite(&genre).filter(|u| u.domaine == DOM_MISSILE).ok_or("Missile inconnu.")?;
            let md = crate::missiles::def(&genre).ok_or("Missile inconnu.")?;
            if md.classe == "intercepteur" {
                return Err(format!("{} est un intercepteur : il part tout seul quand un missile ennemi vise une zone qu'il couvre.", ud.nom));
            }
            if m.pays[&pid].materiel.get(&genre).copied().unwrap_or(0) == 0 {
                return Err(format!("Aucun {} en stock : produisez-en ou achetez-en au marché.", ud.nom));
            }
            let flotte = md.antinavire && crate::marine::flotte_ennemie(m, pid, cible).is_some();
            let ok = flotte || m.cases[cible].proprio.map(|o| hostile(m, pid, o)).unwrap_or(false);
            if !ok {
                return Err("La cible doit appartenir à une nation en guerre avec vous.".into());
            }
            crate::equilibre::viser(m, pid, m.cases[cible].proprio, maint)?;
            // Ogive choisie (le missile nucleaire n'emporte que du nucleaire).
            let ogive = if genre == "missile_nucleaire" { "nucleaire" } else { match s(cmd, "ogive") { "" => "conventionnelle", o => o } };
            let og = crate::missiles::OGIVES.iter().find(|x| x.0 == ogive).ok_or("Ogive inconnue.")?;
            if ogive == "nucleaire" && !md.nucleaire {
                return Err(format!("{} ne peut pas porter d'ogive nucléaire.", ud.nom));
            }
            let nucleaire = ogive == "nucleaire";
            // Depart : le lanceur le plus proche a portee (silo, lanceur mobile,
            // navire, sous-marin, avion, batterie cotiere).
            let (depart, d, lanceur) = crate::missiles::depart(m, pid, &genre, cible)?;
            let supplement = (ud.cout[CR] * og.2).ceil();
            if supplement > 0.0 && m.pays[&pid].res[CR] < supplement {
                return Err(format!("Ogive {} : il faut {} crédits.", og.1.to_lowercase(), supplement));
            }
            let e = m.echelle();
            // Arme nucleaire : soit de la matiere fissile brute (uranium enrichi
            // ou plutonium) + des explosifs de mise a feu, soit des ogives
            // fabriquees (ogive nucleaire, bombe H) qui contiennent deja tout.
            if nucleaire && !m.pays[&pid].a(TECH_FINALE) {
                return Err("L'arme nucléaire exige la technologie finale « Dissuasion nucléaire » (tout l'arbre de recherche).".into());
            }
            let (matiere, explosifs, fissile) = if nucleaire && matches!(s(cmd, "fissile"), "ogive" | "ogive_h") {
                let objet = if s(cmd, "fissile") == "ogive_h" { "ogive_h" } else { "ogive_nucleaire" };
                let n = cmd.get("matiere").and_then(|v| v.as_f64()).unwrap_or(1.0).floor();
                if !(1.0..=100_000.0).contains(&n) {
                    return Err("Nombre d'ogives invalide.".into());
                }
                let dispo = fab::qte(&m.pays[&pid].stock, objet);
                if dispo + 1e-9 < n {
                    return Err(format!("Il faut {} × {} (vous en avez {}). Fabriquez-en au complexe industriel.", n, fab::nom_objet(objet), dispo.floor()));
                }
                fab::ajouter(&mut m.pays.get_mut(&pid).unwrap().stock, objet, -n);
                (n, 0.0, s(cmd, "fissile").to_string())
            } else if nucleaire {
                let kg = cmd.get("matiere").and_then(|v| v.as_f64()).unwrap_or(20.0);
                if !(5.0..=1_000_000.0).contains(&kg) {
                    return Err("Matière fissile : au moins 5 kg.".into());
                }
                let fissile = if s(cmd, "fissile") == "plutonium" { "plutonium" } else { "uranium" };
                let mini = explosifs_requis(kg);
                let expl = cmd.get("explosifs").and_then(|v| v.as_f64()).unwrap_or(mini).max(mini).min(mini * 2.0).ceil();
                let p = &m.pays[&pid];
                let dispo = if fissile == "plutonium" { fab::qte(&p.stock, "Pu") } else { p.ur_enrichi };
                if dispo + 1e-9 < kg {
                    return Err(format!(
                        "Il faut {} kg de {} (vous en avez {}).",
                        kg, if fissile == "plutonium" { "plutonium" } else { "uranium enrichi" }, dispo.floor()
                    ));
                }
                if fab::qte(&p.stock, "explosifs") + 1e-9 < expl {
                    return Err(format!("Il faut {} explosifs pour la mise à feu (Fabrique niveau 2).", expl));
                }
                let p = m.pays.get_mut(&pid).unwrap();
                if fissile == "plutonium" {
                    fab::ajouter(&mut p.stock, "Pu", -kg);
                } else {
                    p.ur_enrichi -= kg;
                }
                fab::ajouter(&mut p.stock, "explosifs", -expl);
                (kg, expl, fissile.to_string())
            } else {
                (0.0, 0.0, String::new())
            };
            crate::armee::retirer(m.pays.get_mut(&pid).unwrap(), &genre, 1);
            m.pays.get_mut(&pid).unwrap().res[CR] -= supplement;
            let duree = (d.max(1.0) / (ud.vitesse * e) * 60.0).max(5.0);
            let mid = m.nouvel_id();
            m.missiles.insert(mid, MissileVol { id: mid, proprio: pid, genre: genre.clone(), depart, cible, progres: 0.0, duree, matiere, explosifs, fissile, ogive: ogive.to_string(), vu: nucleaire });
            if let Some(p) = m.pays.get_mut(&pid) {
                p.stats.missiles_lances += 1;
            }
            let nom = m.nom_pays(pid);
            if nucleaire {
                m.evenement(None, "nucleaire", format!("ALERTE MONDIALE : lancement nucléaire détecté depuis {} !", nom), Some(cible));
                crate::diplomatie::tir_nucleaire(m, pid);
            }
            if let Some(o) = m.cases[cible].proprio.filter(|_| nucleaire) {
                m.attaque(o, format!("Missile entrant tiré par {} ! Impact dans {} s.", nom, (duree / regles.vitesse).round()), Some(cible));
            }
            Ok(format!("{} lancé depuis {} (ogive {}), impact dans {} s.", ud.nom, crate::missiles::nom_lanceur(lanceur), og.1.to_lowercase(), (duree / regles.vitesse).round()))
        }
        "deployer" => {
            let c = u(cmd, "case").ok_or("Case manquante.")? as usize;
            crate::missiles::deployer(m, pid, s(cmd, "lanceur"), c)
        }
        "replier" => {
            let id = u(cmd, "id").ok_or("Lanceur manquant.")? as u32;
            crate::missiles::replier(m, pid, id)
        }

        // ── Strategie, commerce, Conseil mondial ──
        "politique" | "decider" | "mission_prime" | "mission_changer" | "ambition" => crate::strategie::commande(m, pid, &b, cmd),
        "accord_rompre" | "embargo" | "resolution" | "voter" | "projet" | "projet_abandonner" => crate::diplomatie::commande(m, pid, &b, cmd),

        // ── Diplomatie ──
        "blocus" | "blocus_lever" | "blocus_briser" => crate::marine::commande(m, pid, cmd),
        "general_nommer" | "general_renvoyer" | "general_front" => crate::generaux::commande(m, pid, cmd),
        "tout_ouvrir" => crate::etapes::tout_ouvrir(m, pid),
        "satellite_lancer" | "satellite_viser" => crate::satellites::commande(m, pid, cmd),
        "vassal_liberer" | "vassal_racheter" | "vassal_revolte" => crate::vassaux::commande(m, pid, &b, cmd),
        "guerre" => {
            let cible = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            declarer_guerre(m, pid, cible)
        }
        "proposer" => {
            let cible = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            let genre = s(cmd, "genre");
            if !matches!(genre, "paix" | "pna" | "alliance" | "commerce") {
                return Err("Proposition inconnue.".into());
            }
            if cible == pid || !m.pays.get(&cible).map(|p| !p.elimine).unwrap_or(false) {
                return Err("Pays invalide.".into());
            }
            let etat = m.relation(pid, cible);
            if genre == "paix" && etat != Etat::Guerre {
                return Err("Vous n'êtes pas en guerre avec ce pays.".into());
            }
            if genre == "pna" && etat != Etat::Paix {
                return Err("Un pacte n'est possible qu'en temps de paix.".into());
            }
            if genre == "alliance" {
                if etat == Etat::Guerre {
                    return Err("Faites d'abord la paix.".into());
                }
                if m.meme_bloc(pid, cible) {
                    return Err("Vous êtes déjà alliés.".into());
                }
                if m.pays[&pid].bloc.is_some() && m.pays[&cible].bloc.is_some() {
                    return Err("Vous êtes chacun dans une alliance : l'un de vous doit d'abord quitter la sienne.".into());
                }
            }
            if genre == "commerce" {
                crate::diplomatie::accord_possible(m, pid, cible)?;
            }
            let (clause, montant) = if genre == "paix" {
                let c = match s(cmd, "clause") { "" => "blanche", c => c };
                let n = cmd.get("montant").and_then(|v| v.as_f64()).unwrap_or(0.0).floor();
                crate::vassaux::paix_separee(m, pid, cible)?;
                crate::diplomatie::clause_valide(m, pid, cible, c, n)?;
                (c.to_string(), n)
            } else {
                (String::new(), 0.0)
            };
            // Une nouvelle offre de paix remplace la precedente.
            if genre == "paix" {
                m.propositions.retain(|x| !(x.de == pid && x.a == cible && x.genre == genre));
            }
            if m.propositions.iter().any(|x| x.de == pid && x.a == cible && x.genre == genre) {
                return Err("Proposition déjà envoyée.".into());
            }
            m.propositions.push(Proposition { de: pid, a: cible, genre: genre.into(), t: maint, clause, montant });
            let nom = m.nom_pays(pid);
            let quoi = match genre { "paix" => "un traité de paix", "alliance" => "une alliance", "commerce" => "un accord commercial", _ => "un pacte de non-agression" };
            m.evenement(Some(cible), "diplomatie", format!("{} vous propose {}.", nom, quoi), None);
            Ok("Proposition envoyée.".into())
        }
        "repondre" => {
            let de = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            let genre = s(cmd, "genre").to_string();
            let accepte = cmd.get("accepte").and_then(|x| x.as_bool()).unwrap_or(false);
            let pos = m
                .propositions
                .iter()
                .position(|x| x.de == de && x.a == pid && x.genre == genre)
                .ok_or("Proposition expirée.")?;
            let prop = m.propositions[pos].clone();
            let (nom, nom_de) = (m.nom_pays(pid), m.nom_pays(de));
            // Un traite impossible a honorer reste sur la table.
            let mut suite = String::new();
            if accepte && genre == "paix" {
                if !m.en_guerre(pid, de) {
                    m.propositions.remove(pos);
                    return Err("La guerre est déjà finie.".into());
                }
                let clause = if prop.clause.is_empty() { "blanche" } else { prop.clause.as_str() };
                crate::vassaux::paix_separee(m, pid, de)?;
                suite = crate::diplomatie::appliquer_clause(m, de, pid, clause, prop.montant)?;
            }
            m.propositions.remove(pos);
            if !accepte {
                m.evenement(Some(de), "diplomatie", format!("{} a rejeté votre proposition.", nom), None);
                return Ok("Proposition rejetée.".into());
            }
            let cle = Monde::cle_rel(pid, de);
            if genre == "alliance" {
                return allier(m, de, pid);
            }
            if genre == "commerce" {
                return crate::diplomatie::signer_accord(m, de, pid);
            }
            if genre == "paix" {
                // Une treve suit la paix : pas de nouvelle guerre le lendemain.
                m.relations.insert(cle, Relation { etat: Etat::Pna, depuis: maint, jusqu: maint + crate::diplomatie::TREVE, ..Default::default() });
                m.propositions.retain(|x| !(x.genre == "paix" && ((x.de == pid && x.a == de) || (x.de == de && x.a == pid))));
                crate::vassaux::paix(m, pid, de);
                for a in m.armees.values_mut() {
                    if a.proprio == pid || a.proprio == de {
                        a.assaut = None;
                        a.bombarde = None;
                    }
                }
                m.evenement(None, "diplomatie", format!("Paix signée entre {} et {}.{}", nom, nom_de, suite), None);
            } else {
                let traites = m.pays[&pid].a("dip_traites") || m.pays[&de].a("dip_traites");
                let duree = DUREE_PNA * if traites { 2 } else { 1 };
                m.relations.insert(cle, Relation { etat: Etat::Pna, depuis: maint, jusqu: maint + duree, ..Default::default() });
                m.evenement(None, "diplomatie", format!("{} et {} signent un pacte de non-agression.", nom, nom_de), None);
            }
            Ok("Accord signé.".into())
        }
        "aide" => {
            let cible = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            let arr = cmd.get("res").and_then(|x| x.as_array()).ok_or("Montants manquants.")?;
            if cible == pid || !m.pays.get(&cible).map(|p| !p.elimine).unwrap_or(false) {
                return Err("Pays invalide.".into());
            }
            if m.en_guerre(pid, cible) {
                return Err("Impossible d'aider un ennemi.".into());
            }
            let mut v = [0.0; NB_RES];
            for i in 0..NB_RES {
                v[i] = arr.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0).max(0.0).floor();
            }
            if v.iter().sum::<f64>() <= 0.0 {
                return Err("Rien à envoyer.".into());
            }
            let p = &m.pays[&pid];
            if !peut_payer(p, &v) {
                return Err(manque(&v, p));
            }
            payer(m.pays.get_mut(&pid).unwrap(), &v);
            rembourser(m.pays.get_mut(&cible).unwrap(), &v, 0.95);
            let valeur = v[CR] + (1..NB_RES).map(|i| v[i] * m.prix[i]).sum::<f64>();
            crate::strategie::compter(m.pays.get_mut(&pid).unwrap(), "aide", valeur);
            let nom = m.nom_pays(pid);
            m.evenement(Some(cible), "diplomatie", format!("{} vous a envoyé une aide ({} unités de ressources).", nom, v.iter().sum::<f64>()), None);
            Ok("Aide envoyée (5 % perdus en transport).".into())
        }
        "espionnage" => {
            let cible = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            espionner(m, pid, cible, s(cmd, "op"))
        }

        // ── Blocs ──
        "bloc_creer" => {
            let p = &m.pays[&pid];
            if !p.a("dip_alliances") {
                return Err("Technologie requise : Traités d'alliance.".into());
            }
            if p.bloc.is_some() {
                return Err("Quittez d'abord votre bloc actuel.".into());
            }
            if crate::vassaux::suzerain(m, pid).is_some() {
                return Err(VASSAL_SANS_BLOC.into());
            }
            if p.influence < 100.0 {
                return Err("Fonder un bloc coûte 100 d'influence.".into());
            }
            let nom = texte_propre(s(cmd, "nom"), 40);
            let sigle = texte_propre(s(cmd, "sigle"), 6).to_uppercase();
            let couleur = s(cmd, "couleur").to_string();
            if nom.chars().count() < 3 || sigle.chars().count() < 2 {
                return Err("Nom (3 car. min.) et sigle (2 à 6 car.) requis.".into());
            }
            if !couleur_valide(&couleur) {
                return Err("Couleur invalide.".into());
            }
            if m.blocs.values().any(|b| b.nom.eq_ignore_ascii_case(&nom) || b.sigle == sigle) {
                return Err("Nom ou sigle déjà pris.".into());
            }
            let id = m.nouvel_id();
            m.blocs.insert(id, Bloc {
                id, nom: nom.clone(), sigle: sigle.clone(), couleur,
                charte: texte_propre(s(cmd, "charte"), 400),
                chef: pid, membres: vec![pid], candidats: vec![], invites: vec![], cree: maint, tresor: 0.0,
            });
            let p = m.pays.get_mut(&pid).unwrap();
            p.influence -= 100.0;
            p.bloc = Some(id);
            let n = m.nom_pays(pid);
            m.evenement(None, "diplomatie", format!("{} fonde un nouveau bloc : {} ({}).", n, nom, sigle), None);
            Ok("Bloc fondé.".into())
        }
        "bloc_postuler" => {
            let bid = u(cmd, "bloc").ok_or("Bloc manquant.")? as u32;
            if m.pays[&pid].bloc.is_some() {
                return Err("Vous êtes déjà dans un bloc.".into());
            }
            let bl = m.blocs.get(&bid).ok_or("Bloc introuvable.")?;
            if bl.membres.iter().any(|&x| m.en_guerre(x, pid)) {
                return Err("Vous êtes en guerre avec un membre de ce bloc.".into());
            }
            if bl.invites.contains(&pid) {
                return rejoindre_bloc(m, pid, bid);
            }
            let chef = bl.chef;
            let bl = m.blocs.get_mut(&bid).unwrap();
            if !bl.candidats.contains(&pid) {
                bl.candidats.push(pid);
            }
            let n = m.nom_pays(pid);
            m.evenement(Some(chef), "diplomatie", format!("{} demande à rejoindre votre bloc.", n), None);
            Ok("Candidature envoyée.".into())
        }
        "bloc_inviter" | "bloc_accepter" | "bloc_refuser" | "bloc_exclure" | "bloc_chef" => {
            let cible = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            let bid = m.pays[&pid].bloc.ok_or("Vous n'avez pas de bloc.")?;
            if m.blocs[&bid].chef != pid {
                return Err("Réservé au dirigeant du bloc.".into());
            }
            match action {
                "bloc_inviter" => {
                    if m.pays.get(&cible).map(|p| p.bloc.is_some() || p.elimine).unwrap_or(true) {
                        return Err("Ce pays ne peut pas être invité.".into());
                    }
                    let bl = m.blocs.get_mut(&bid).unwrap();
                    if !bl.invites.contains(&cible) {
                        bl.invites.push(cible);
                    }
                    let (n, nb) = (m.nom_pays(pid), m.blocs[&bid].nom.clone());
                    m.evenement(Some(cible), "diplomatie", format!("{} vous invite à rejoindre le bloc {}.", n, nb), None);
                    Ok("Invitation envoyée.".into())
                }
                "bloc_accepter" => {
                    if !m.blocs[&bid].candidats.contains(&cible) {
                        return Err("Aucune candidature de ce pays.".into());
                    }
                    if m.pays.get(&cible).map(|p| p.bloc.is_some()).unwrap_or(true) {
                        m.blocs.get_mut(&bid).unwrap().candidats.retain(|&x| x != cible);
                        return Err("Ce pays a déjà rejoint un autre bloc.".into());
                    }
                    rejoindre_bloc(m, cible, bid)
                }
                "bloc_refuser" => {
                    let bl = m.blocs.get_mut(&bid).unwrap();
                    bl.candidats.retain(|&x| x != cible);
                    bl.invites.retain(|&x| x != cible);
                    Ok("Candidature refusée.".into())
                }
                "bloc_exclure" => {
                    if cible == pid || !m.blocs[&bid].membres.contains(&cible) {
                        return Err("Membre invalide.".into());
                    }
                    quitter_bloc(m, cible);
                    let nb = m.blocs.get(&bid).map(|b| b.nom.clone()).unwrap_or_default();
                    m.evenement(Some(cible), "alerte", format!("Vous avez été exclu du bloc {}.", nb), None);
                    Ok("Membre exclu.".into())
                }
                _ => {
                    if !m.blocs[&bid].membres.contains(&cible) {
                        return Err("Membre invalide.".into());
                    }
                    m.blocs.get_mut(&bid).unwrap().chef = cible;
                    m.evenement(Some(cible), "diplomatie", "Vous dirigez désormais votre bloc.".into(), None);
                    Ok("Direction transmise.".into())
                }
            }
        }
        "bloc_quitter" => {
            if m.pays[&pid].bloc.is_none() {
                return Err("Vous n'avez pas de bloc.".into());
            }
            quitter_bloc(m, pid);
            Ok("Vous avez quitté le bloc.".into())
        }
        "bloc_charte" => {
            let bid = m.pays[&pid].bloc.ok_or("Vous n'avez pas de bloc.")?;
            let bl = m.blocs.get_mut(&bid).unwrap();
            if bl.chef != pid {
                return Err("Réservé au dirigeant du bloc.".into());
            }
            bl.charte = texte_propre(s(cmd, "charte"), 400);
            Ok("Charte mise à jour.".into())
        }
        "bloc_don" => {
            let bid = m.pays[&pid].bloc.ok_or("Vous n'avez pas de bloc.")?;
            let montant = cmd.get("montant").and_then(|x| x.as_f64()).unwrap_or(0.0).floor();
            if montant <= 0.0 || m.pays[&pid].res[CR] < montant {
                return Err("Montant invalide.".into());
            }
            m.pays.get_mut(&pid).unwrap().res[CR] -= montant;
            m.blocs.get_mut(&bid).unwrap().tresor += montant;
            Ok(format!("{} crédits versés au trésor commun.", montant))
        }
        "bloc_verser" => {
            let bid = m.pays[&pid].bloc.ok_or("Vous n'avez pas de bloc.")?;
            let cible = u(cmd, "pays").ok_or("Pays manquant.")? as u32;
            let montant = cmd.get("montant").and_then(|x| x.as_f64()).unwrap_or(0.0).floor();
            let bl = &m.blocs[&bid];
            if bl.chef != pid {
                return Err("Réservé au dirigeant du bloc.".into());
            }
            if !bl.membres.contains(&cible) || montant <= 0.0 || bl.tresor < montant {
                return Err("Versement impossible.".into());
            }
            m.blocs.get_mut(&bid).unwrap().tresor -= montant;
            m.pays.get_mut(&cible).unwrap().res[CR] += montant;
            m.evenement(Some(cible), "diplomatie", format!("Le trésor du bloc vous verse {} crédits.", montant), None);
            Ok("Versement effectué.".into())
        }

        // ── Marche mondial ──
        "marche" if s(cmd, "genre") == "unite" => {
            // Equipement militaire livre cle en main (meme sans la technologie,
            // mais plus cher), sauf l'arme nucleaire.
            let ud = unite(s(cmd, "unite")).ok_or("Unité inconnue.")?;
            if ud.id == "missile_nucleaire" {
                return Err("L'arme nucléaire ne s'achète pas.".into());
            }
            let qte = u(cmd, "qte").unwrap_or(1).clamp(1, 20) as u32;
            let p = &m.pays[&pid];
            let total = prix_unite_marche(p, ud, &m.prix) * qte as f64;
            if p.res[CR] < total {
                return Err(format!("Il faut {} crédits.", total));
            }
            // Livraison : a un batiment capable de l'accueillir, sinon a la
            // capitale pour les troupes terrestres.
            let dest = (0..m.cases.len())
                .find(|&i| m.cases[i].proprio == Some(pid) && m.cases[i].bat.as_deref() == Some(ud.batiment))
                .or(if ud.domaine == DOM_TERRE { Some(p.capitale) } else { None })
                .ok_or(format!("Il faut un(e) {} pour recevoir cette unité.", bat(ud.batiment).map(|d| d.nom.to_lowercase()).unwrap_or_default()))?;
            m.pays.get_mut(&pid).unwrap().res[CR] -= total;
            let mut lot = BTreeMap::new();
            lot.insert(ud.id.to_string(), qte);
            deposer_unites(m, pid, dest, &lot);
            m.evenement(Some(pid), "militaire", format!("{} × {} achetés au marché et livrés.", qte, ud.nom), Some(dest));
            Ok(format!("{} × {} livrés pour {} crédits.", qte, ud.nom, total))
        }
        "marche" if s(cmd, "genre") == "vendre_unite" => {
            // Revente d'unites au repos : 40 % de leur prix d'achat au marche.
            let ud = unite(s(cmd, "unite")).ok_or("Unité inconnue.")?;
            let mut reste = u(cmd, "qte").unwrap_or(1).clamp(1, 500) as u32;
            let voulu = reste;
            let prix_u = (prix_unite_marche(&m.pays[&pid], ud, &m.prix) / if ud.tech.is_empty() || m.pays[&pid].a(ud.tech) { 1.5 } else { 2.5 } * 0.6).floor();
            // Materiel national (une seule armee, armee.rs).
            let dispo = m.pays[&pid].materiel.get(ud.id).copied().unwrap_or(0);
            let pris = dispo.min(reste);
            crate::armee::retirer(m.pays.get_mut(&pid).unwrap(), ud.id, pris);
            reste -= pris;
            let vendues = voulu - reste;
            if vendues == 0 {
                return Err(format!("Aucun(e) {} dans votre matériel.", ud.nom.to_lowercase()));
            }
            let total = prix_u * vendues as f64;
            m.pays.get_mut(&pid).unwrap().res[CR] += total;
            Ok(format!("{} × {} vendus pour {} crédits.", vendues, ud.nom, total))
        }
        "marche" if s(cmd, "genre") == "vendre_service" => {
            let quoi = s(cmd, "service");
            let qte = u(cmd, "qte").unwrap_or(0).clamp(1, 5000) as f64;
            let p = m.pays.get_mut(&pid).unwrap();
            let (dispo, prix_u) = match quoi {
                "recherche" => (p.recherche_stock, PRIX_POINT_RECHERCHE / 2.0),
                "influence" => (p.influence, PRIX_INFLUENCE / 5.0),
                _ => return Err("Service inconnu.".into()),
            };
            if dispo < qte {
                return Err(format!("Vous n'avez que {} points.", dispo.floor()));
            }
            match quoi {
                "recherche" => p.recherche_stock -= qte,
                _ => p.influence -= qte,
            }
            let total = (prix_u * qte).floor();
            p.res[CR] += total;
            Ok(format!("{} points vendus pour {} crédits.", qte, total))
        }
        "marche" if s(cmd, "genre") == "service" => {
            let quoi = s(cmd, "service");
            let qte = u(cmd, "qte").unwrap_or(0).clamp(1, 5000) as f64;
            let (prix_u, nom) = match quoi {
                "recherche" => (PRIX_POINT_RECHERCHE, "points de recherche"),
                "influence" => (PRIX_INFLUENCE, "points d'influence"),
                _ => return Err("Service inconnu.".into()),
            };
            let total = (prix_u * qte).ceil();
            let p = m.pays.get_mut(&pid).unwrap();
            if p.res[CR] < total {
                return Err(format!("Il faut {} crédits.", total));
            }
            p.res[CR] -= total;
            match quoi {
                "recherche" => p.recherche_stock += qte,
                _ => p.influence = (p.influence + qte).min(1000.0),
            }
            Ok(format!("{} {} achetés pour {} crédits.", qte, nom, total))
        }
        "marche" => {
            let r = u(cmd, "res").ok_or("Ressource manquante.")? as usize;
            let qte = cmd.get("qte").and_then(|x| x.as_f64()).unwrap_or(0.0).floor().clamp(0.0, 5000.0);
            if r == CR || r >= NB_RES || qte <= 0.0 {
                return Err("Ordre invalide.".into());
            }
            if RESSOURCES[r].prix_base <= 0.0 {
                return Err(format!("{} ne s'échange pas au marché.", RESSOURCES[r].nom));
            }
            let achat = s(cmd, "sens") == "achat";
            let p = &m.pays[&pid];
            let frais = frais_marche(p) + if crate::marine::bloque(m, pid).is_some() { crate::marine::FRAIS } else { 0.0 };
            let prix = m.prix[r];
            let base = RESSOURCES[r].prix_base;
            if achat {
                let total = (prix * qte * (1.0 + frais)).ceil();
                if p.res[CR] < total {
                    return Err(format!("Il faut {} crédits.", total));
                }
                if p.res[r] + qte > b.stock {
                    return Err("Stockage insuffisant (construisez des entrepôts).".into());
                }
                let p = m.pays.get_mut(&pid).unwrap();
                p.res[CR] -= total;
                p.res[r] += qte;
                crate::strategie::compter(p, "commerce", total);
                m.prix[r] = (prix * (1.0 + 0.05 * qte / 1000.0)).min(base * 4.0);
                Ok(format!("Achat de {} {} pour {} crédits.", qte, RESSOURCES[r].nom.to_lowercase(), total))
            } else {
                if p.res[r] < qte {
                    return Err("Stock insuffisant.".into());
                }
                let bonus = if p.a("eco_mondialisation") { 1.2 } else { 1.0 };
                let total = (prix * qte * (1.0 - frais) * bonus).floor();
                let p = m.pays.get_mut(&pid).unwrap();
                p.res[r] -= qte;
                p.res[CR] += total;
                crate::strategie::compter(p, "commerce", total);
                m.prix[r] = (prix * (1.0 - 0.05 * qte / 1000.0)).max(base * 0.25);
                Ok(format!("Vente de {} {} pour {} crédits.", qte, RESSOURCES[r].nom.to_lowercase(), total))
            }
        }

        // ── Profil ──
        "profil" => {
            let devise = texte_propre(s(cmd, "devise"), 80);
            let couleur = s(cmd, "couleur").to_string();
            let embleme = s(cmd, "embleme").to_string();
            let p = m.pays.get_mut(&pid).unwrap();
            p.devise = devise;
            if couleur_valide(&couleur) {
                p.couleur = couleur;
            }
            if EMBLEMES.contains(&embleme.as_str()) {
                p.embleme = embleme;
            }
            // Force le rafraichissement des frontieres chez tout le monde.
            let cases: Vec<usize> = (0..m.cases.len()).filter(|&i| m.cases[i].proprio == Some(pid)).collect();
            for i in cases {
                m.toucher(i);
            }
            Ok("Profil mis à jour.".into())
        }

        // ── Chat ──
        "chat" => {
            let texte = texte_propre(s(cmd, "texte"), 300);
            if texte.is_empty() {
                return Err("Message vide.".into());
            }
            let canal = if s(cmd, "canal") == "bloc" {
                let bid = m.pays[&pid].bloc.ok_or("Vous n'avez pas de bloc.")?;
                format!("bloc:{}", bid)
            } else {
                "global".to_string()
            };
            let recent = m.chat.iter().rev().take(20).filter(|c| c.auteur == j.nom && maint * 1000 - c.t < 5000).count();
            if recent >= 3 {
                return Err("Doucement : 3 messages max. toutes les 5 secondes.".into());
            }
            m.prochain_msg += 1;
            let p = &m.pays[&pid];
            let msg = MessageChat {
                id: m.prochain_msg,
                canal,
                auteur: j.nom.to_string(),
                pays: p.nom.clone(),
                couleur: p.couleur.clone(),
                texte,
                t: chrono::Utc::now().timestamp_millis(),
            };
            m.chat.push_back(msg);
            while m.chat.len() > 400 {
                m.chat.pop_front();
            }
            Ok(String::new())
        }
        _ => Err("Action inconnue.".into()),
    }
}

fn rejoindre(m: &mut Monde, j: &Joueur, cmd: &Value, regles: &Regles) -> Result<String, String> {
    if pays_du_joueur(m, j.user_id).is_some() {
        return Err("Vous dirigez déjà une nation.".into());
    }
    // Carte du monde : on choisit un vrai pays libre, dont la nation prend
    // le nom.
    let reel = if m.monde_reel {
        let k = u(cmd, "pays_reel").filter(|&k| k >= 1 && k <= 255 && m.pays_reel_jouable(k as u8)).ok_or("Choisissez un pays (les pays de moins de 10 cases ne sont pas jouables).")? as u8;
        if let Some(autre) = pays_reel_occupe(m, k) {
            return Err(format!("{} est déjà dirigé par {}.", crate::monde::pays_reels()[k as usize - 1].nom, m.pays[&autre].joueur));
        }
        Some(k)
    } else {
        None
    };
    let nom = match reel {
        Some(k) => crate::monde::pays_reels()[k as usize - 1].nom.clone(),
        None => texte_propre(s(cmd, "nom"), 28),
    };
    if nom.chars().count() < 3 && reel.is_none() {
        return Err("Le nom doit faire au moins 3 caractères.".into());
    }
    // Ancienne nation aneantie qui portait ce nom : elle le libere.
    if m.pays.values().any(|p| p.nom.eq_ignore_ascii_case(&nom) && !(reel.is_some() && p.elimine)) {
        return Err("Ce nom est déjà pris.".into());
    }
    let couleur = s(cmd, "couleur").to_string();
    if !couleur_valide(&couleur) {
        return Err("Couleur invalide.".into());
    }
    let spe = s(cmd, "spe");
    specialisation(spe).ok_or("Choisissez une spécialisation.")?;
    let embleme = s(cmd, "embleme");
    let embleme = if EMBLEMES.contains(&embleme) { embleme } else { "star" };
    let pid = m.nouvel_id();
    let maint = maintenant();
    m.pays.insert(pid, Pays {
        id: pid,
        user_id: j.user_id,
        joueur: j.nom.to_string(),
        nom: nom.clone(),
        couleur,
        embleme: embleme.into(),
        devise: texte_propre(s(cmd, "devise"), 80),
        spe: spe.into(),
        capitale: 0,
        res: [0.0; NB_RES],
        pop: 0.0,
        influence: 0.0,
        recherche_stock: 0.0,
        techs: vec![],
        recherche: None,
        recherche_prog: 0.0,
        file_recherche: vec![],
        chantiers: vec![],
        productions: vec![],
        protection: 0,
        cree: maint,
        actif: maint,
        stats: Stats::default(),
        bloc: None,
        elimine: false,
        amelio: BTreeMap::new(),
        ur_enrichi: 0.0,
        etape: 1,
        etape_depuis: maint,
        troupes: 0.0,
        stock: Default::default(),
        fabrications: vec![],
        pays_reel: 0,
        ages: vec![],
        sync: 0.0,
        fecondite: 0.0,
        religion: 0,
        prime_natalite: 0.0,
        naissances: 0.0,
        deces: 0.0,
        cout_natalite: 0.0,
        recrut_auto: true,
        formation: vec![],
        tva: 0.2,
        materiel: BTreeMap::new(),
        recherche_debut: 0,
        regime: 0,
        soumission: 0.0,
        opinion: 60.0,
        opinion_facteurs: vec![],
        deuil: 0.0,
        gloire: 0.0,
        greve: false,
        part_defense: 0.5,
        front_prioritaire: None,
        experience: 0.6,
        entrainement: 0,
        qualifs: BTreeMap::new(),
        qualif_formation: vec![],
        lanceurs: vec![],
        nb_bat: Default::default(),
        strat: Default::default(),
        reseau: Default::default(),
        generaux: vec![],
        satellites: vec![],
    });
    let installe = match reel {
        Some(k) => installer_pays_reel(m, pid, k, regles),
        None => installer_pays(m, pid, regles),
    };
    if let Err(e) = installe {
        m.pays.remove(&pid);
        return Err(e);
    }
    let cap = m.pays[&pid].capitale;
    m.evenement(None, "diplomatie", format!("Une nouvelle nation voit le jour : {}.", nom), Some(cap));
    m.evenement(Some(pid), "construction", format!("Bienvenue, dirigeant de {} ! Votre capitale est fondée.", nom), Some(cap));
    crate::invitations::accueillir(m, pid, s(cmd, "ami"));
    Ok("Nation fondée.".into())
}

fn declarer_guerre(m: &mut Monde, pid: u32, cible: u32) -> Result<String, String> {
    let maint = maintenant();
    if cible == pid {
        return Err("Déclarer la guerre à soi-même ?".into());
    }
    let pc = m.pays.get(&cible).filter(|p| !p.elimine).ok_or("Pays introuvable.")?;
    crate::vassaux::guerre_permise(m, pid, cible)?;
    if m.meme_bloc(pid, cible) {
        return Err("Impossible d'attaquer un membre de votre propre bloc.".into());
    }
    if m.en_guerre(pid, cible) {
        return Err("Vous êtes déjà en guerre.".into());
    }
    if pc.protection > maint {
        return Err(format!(
            "Cette nation est sous protection des nouveaux venus encore {} h.",
            (pc.protection - maint) / 3600 + 1
        ));
    }
    if let Some(r) = m.relations.get(&Monde::cle_rel(pid, cible)) {
        if r.etat == Etat::Pna && r.jusqu > maint {
            return Err("Un pacte de non-agression vous lie encore à ce pays.".into());
        }
    }
    if let Some(e) = crate::diplomatie::guerre_interdite(m, pid) {
        return Err(e);
    }
    if m.pays[&pid].influence < 10.0 {
        return Err("Déclarer une guerre coûte 10 d'influence.".into());
    }
    {
        let p = m.pays.get_mut(&pid).unwrap();
        p.influence -= 10.0;
        p.protection = 0;
    }
    let geant = crate::equilibre::juger(m, pid, cible);
    // Article 5 : le bloc de la cible, son suzerain et leurs vassaux entrent
    // en guerre ; les vassaux de l'attaquant le suivent.
    let (attaquants, adversaires) = crate::vassaux::camps(m, pid, cible);
    for &a in &attaquants {
        for &x in &adversaires {
            if a == x || (a != pid && (m.en_guerre(a, x) || m.meme_bloc(a, x))) {
                continue;
            }
            crate::diplomatie::guerre(m, a, x);
            m.relations.insert(Monde::cle_rel(a, x), Relation { etat: Etat::Guerre, depuis: maint, ..Default::default() });
            m.propositions.retain(|p| !((p.de == a && p.a == x) || (p.de == x && p.a == a)));
        }
    }
    let (na, nc) = (m.nom_pays(pid), m.nom_pays(cible));
    m.evenement(None, "guerre", format!("{} déclare la guerre à {} !", na, nc), Some(m.pays[&cible].capitale));
    m.attaque(cible, format!("{} vous déclare la guerre !", na), Some(m.pays[&cible].capitale));
    for &v in &attaquants[1..] {
        m.evenement(Some(v), "alerte", format!("Votre suzerain {} déclare la guerre à {} : vous le suivez.", na, nc), None);
    }
    if let Some(bn) = m.pays[&cible].bloc.and_then(|b| m.blocs.get(&b)).filter(|b| b.membres.len() > 1).map(|b| b.nom.clone()) {
        m.evenement(None, "guerre", format!("Défense collective : tout le bloc {} entre en guerre contre {}.", bn, na), None);
    }
    for &x in &adversaires[1..] {
        m.evenement(Some(x), "alerte", format!("{} vous a déclaré la guerre !", na), None);
    }
    Ok(if geant {
        format!("Guerre déclarée à {}. Le monde vous condamne : votre influence et votre opinion chutent.", nc)
    } else {
        format!("Guerre déclarée à {}.", nc)
    })
}

/// Alliance acceptee : celui qui n'a pas d'alliance rejoint celle de l'autre,
/// ou une nouvelle alliance est fondee pour les deux (chef : `de`).
fn allier(m: &mut Monde, de: u32, a: u32) -> Result<String, String> {
    if [de, a].iter().any(|&x| crate::vassaux::suzerain(m, x).is_some()) {
        return Err(VASSAL_SANS_BLOC.into());
    }
    match (m.pays[&de].bloc, m.pays[&a].bloc) {
        (Some(b), None) => rejoindre_bloc(m, a, b),
        (None, Some(b)) => rejoindre_bloc(m, de, b),
        (Some(_), Some(_)) => Err("Vous êtes chacun dans une alliance : l'un de vous doit d'abord quitter la sienne.".into()),
        (None, None) => {
            let (n1, n2) = (m.nom_pays(de), m.nom_pays(a));
            let mut nom = format!("Alliance {} – {}", n1, n2).chars().take(40).collect::<String>();
            let mut sigle: String = n1.chars().filter(|c| c.is_alphabetic()).take(2).chain(n2.chars().filter(|c| c.is_alphabetic()).take(2)).collect::<String>().to_uppercase();
            let id = m.nouvel_id();
            if m.blocs.values().any(|b| b.nom == nom || b.sigle == sigle) {
                nom = format!("Alliance {}", id);
                sigle = format!("A{}", id % 10000);
            }
            let couleur = m.pays[&de].couleur.clone();
            m.blocs.insert(id, Bloc {
                id, nom: nom.clone(), sigle, couleur, charte: String::new(),
                chef: de, membres: vec![de, a], candidats: vec![], invites: vec![], cree: maintenant(), tresor: 0.0,
            });
            for p in [de, a] {
                m.pays.get_mut(&p).unwrap().bloc = Some(id);
                for b in m.blocs.values_mut() {
                    b.candidats.retain(|&x| x != p);
                    b.invites.retain(|&x| x != p);
                }
            }
            m.evenement(None, "diplomatie", format!("{} et {} fondent l'{}.", n1, n2, nom), None);
            Ok(format!("Alliance fondée : {}.", nom))
        }
    }
}

fn rejoindre_bloc(m: &mut Monde, pid: u32, bid: u32) -> Result<String, String> {
    if crate::vassaux::suzerain(m, pid).is_some() {
        return Err(VASSAL_SANS_BLOC.into());
    }
    let bl = m.blocs.get(&bid).ok_or("Bloc introuvable.")?;
    if bl.membres.len() >= TAILLE_MAX_BLOC {
        return Err(format!("Bloc complet ({} membres max.).", TAILLE_MAX_BLOC));
    }
    if bl.membres.iter().any(|&x| m.en_guerre(x, pid)) {
        return Err("Ce pays est en guerre avec un membre du bloc.".into());
    }
    let bl = m.blocs.get_mut(&bid).unwrap();
    bl.membres.push(pid);
    bl.candidats.retain(|&x| x != pid);
    bl.invites.retain(|&x| x != pid);
    let nb = bl.nom.clone();
    for b in m.blocs.values_mut() {
        b.candidats.retain(|&x| x != pid);
        b.invites.retain(|&x| x != pid);
    }
    m.pays.get_mut(&pid).unwrap().bloc = Some(bid);
    let n = m.nom_pays(pid);
    m.evenement(None, "diplomatie", format!("{} rejoint le bloc {}.", n, nb), None);
    Ok(format!("Bienvenue dans le bloc {}.", nb))
}

pub fn quitter_bloc(m: &mut Monde, pid: u32) {
    let Some(bid) = m.pays.get(&pid).and_then(|p| p.bloc) else { return };
    if let Some(p) = m.pays.get_mut(&pid) {
        p.bloc = None;
    }
    let Some(bl) = m.blocs.get_mut(&bid) else { return };
    bl.membres.retain(|&x| x != pid);
    if bl.membres.is_empty() {
        let nom = bl.nom.clone();
        m.blocs.remove(&bid);
        m.evenement(None, "diplomatie", format!("Le bloc {} est dissous.", nom), None);
    } else if bl.chef == pid {
        bl.chef = bl.membres[0];
        let chef = bl.chef;
        m.evenement(Some(chef), "diplomatie", "Vous héritez de la direction de votre bloc.".into(), None);
    }
}

fn espionner(m: &mut Monde, pid: u32, cible: u32, op: &str) -> Result<String, String> {
    if !m.pays[&pid].a("dip_espionnage") {
        return Err("Technologie requise : Services secrets.".into());
    }
    if cible == pid || !m.pays.get(&cible).map(|p| !p.elimine).unwrap_or(false) {
        return Err("Cible invalide.".into());
    }
    if m.meme_bloc(pid, cible) {
        return Err("On n'espionne pas ses alliés… pas officiellement.".into());
    }
    let cout = match op {
        "sabotage" => 30.0,
        "vol" => 40.0,
        "destabilisation" => 25.0,
        _ => return Err("Opération inconnue.".into()),
    };
    if m.pays[&pid].influence < cout {
        return Err(format!("Il faut {} d'influence.", cout));
    }
    m.pays.get_mut(&pid).unwrap().influence -= cout;
    let bl = bilans(m);
    let amb = bl.get(&cible).map(|b| b.n("ambassade")).unwrap_or(0.0);
    let chance = (0.65 - 0.06 * amb).max(0.15);
    let mut rng = rand::thread_rng();
    let (na, nc) = (m.nom_pays(pid), m.nom_pays(cible));
    if rng.gen::<f64>() >= chance {
        m.evenement(Some(cible), "alerte", format!("Un réseau d'espions de {} a été démantelé sur votre sol.", na), None);
        return Ok(format!("Échec : vos agents ont été capturés par {}.", nc));
    }
    match op {
        "sabotage" => {
            let cibles: Vec<usize> = (0..m.cases.len())
                .filter(|&i| m.cases[i].proprio == Some(cible) && m.cases[i].bat.is_some() && m.cases[i].bat.as_deref() != Some("capitale"))
                .collect();
            let Some(&i) = cibles.choose(&mut rng) else {
                return Ok("Aucune cible industrielle à saboter.".into());
            };
            let nom_b = m.cases[i].bat.clone().and_then(|b| bat(&b)).map(|d| d.nom).unwrap_or("?");
            reduire_batiment(m, i, 1);
            m.evenement(Some(cible), "alerte", format!("Sabotage ! Votre {} a été endommagé.", nom_b.to_lowercase()), Some(i));
            Ok(format!("Sabotage réussi : {} de {} endommagé.", nom_b, nc))
        }
        "vol" => {
            let c = m.pays.get_mut(&cible).unwrap();
            let vole = (c.recherche_prog * 0.15 + c.recherche_stock * 0.15).floor().max(15.0);
            c.recherche_stock = (c.recherche_stock - c.recherche_stock * 0.15).max(0.0);
            c.recherche_prog = (c.recherche_prog - c.recherche_prog * 0.15).max(0.0);
            m.pays.get_mut(&pid).unwrap().recherche_stock += vole;
            m.evenement(Some(cible), "alerte", "Fuite de données : une partie de vos travaux de recherche a été dérobée.".into(), None);
            Ok(format!("Vol technologique réussi : +{} points de recherche.", vole))
        }
        _ => {
            let c = m.pays.get_mut(&cible).unwrap();
            c.influence = (c.influence - 40.0).max(0.0);
            c.pop *= 0.97;
            m.evenement(Some(cible), "alerte", "Troubles intérieurs : une campagne de déstabilisation frappe le pays.".into(), None);
            Ok(format!("Déstabilisation réussie : {} perd de l'influence.", nc))
        }
    }
}

/// Sert aussi au classement : score global d'un pays.
pub fn scores(p: &Pays, b: &Bilan) -> Value {
    let eco = (b.prod[CR] - b.conso[CR]).max(0.0);
    let techno: f64 = p.techs.iter().filter_map(|t| tech(t)).map(|t| t.cout).sum::<f64>() / 100.0;
    let diplo = p.influence + b.n("ambassade") * 10.0 + if p.bloc.is_some() { 25.0 } else { 0.0 };
    let global = b.puissance * 0.6 + eco * 1.5 + b.cases as f64 * 25.0 + techno * 6.0 + 4.4 * p.pop.max(0.0).sqrt() + diplo;
    json!({
        "global": global.round(),
        "militaire": b.puissance.round(),
        "economie": eco.round(),
        "territoire": b.cases,
        "technologie": p.techs.len(),
        "population": p.pop.round(),
        "diplomatie": diplo.round(),
        "victoires": p.stats.combats_gagnes,
        "destructions": p.stats.unites_detruites.round(),
    })
}

#[cfg(test)]
mod tests_armes {
    use super::*;

    /// Antimatiere : toute la zone redevient neutre, meme chez le tireur, et
    /// le centre devient de la mer (cratere).
    #[test]
    fn antimatiere_prend_le_territoire_et_creuse() {
        let regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(60, 40, 7);
        crate::essais::fonder(&mut m, 1, &regles);
        let pid = *m.pays.keys().next().unwrap();
        let cible = m.pays[&pid].capitale;
        frappe_speciale(&mut m, pid, "bombe_antimatiere", cible);
        assert!(m.rayon(cible, 3).iter().all(|&v| m.cases[v].proprio != Some(pid)), "le tireur perd aussi sa terre");
        assert!(m.rayon(cible, RAYON_CRATERE).iter().all(|&v| m.cases[v].terrain == T_MER), "cratere inonde");
        assert!(m.effets.iter().any(|e| e.genre == "antimatiere" && e.rayon == 3));
    }

    /// L'arme nucleaire : tout l'arbre d'abord, puis 14 jours au moins.
    #[test]
    fn nucleaire_exige_tout_l_arbre_et_du_temps() {
        let regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(60, 40, 7);
        crate::essais::fonder(&mut m, 1, &regles);
        let pid = *m.pays.keys().next().unwrap();
        let j = Joueur { user_id: m.pays[&pid].user_id, nom: "Test", admin: false, triche: false };
        let cmd = json!({ "action": "rechercher", "tech": TECH_FINALE });
        assert!(commande(&mut m, &j, &cmd, &regles).is_err(), "arbre incomplet : refuse");
        let p = m.pays.get_mut(&pid).unwrap();
        p.techs = TECHS.iter().filter(|t| t.id != TECH_FINALE).map(|t| t.id.to_string()).collect();
        p.recherche_stock = 1.0e9;
        assert!(commande(&mut m, &j, &cmd, &regles).is_ok(), "arbre complet : accepte");
        // Meme avec des points a revendre, rien n'est fini avant 14 jours.
        tick(&mut m, 1.0);
        assert!(!m.pays[&pid].a(TECH_FINALE));
        assert!(m.pays[&pid].recherche_prog < tech(TECH_FINALE).unwrap().cout * 0.01);
        m.pays.get_mut(&pid).unwrap().recherche_debut -= DUREE_FINALE;
        tick(&mut m, 1.0);
        assert!(m.pays[&pid].a(TECH_FINALE), "14 jours plus tard : acquise");
    }

    /// Recette qui debloque un batiment : la centrale a fusion exige un
    /// reacteur a fusion fabrique, consomme a la construction.
    #[test]
    fn centrale_fusion_exige_un_reacteur() {
        let regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(60, 40, 7);
        crate::essais::fonder(&mut m, 1, &regles);
        let pid = *m.pays.keys().next().unwrap();
        let uid = m.pays[&pid].user_id;
        let j = Joueur { user_id: uid, nom: "Test", admin: false, triche: false };
        let cap = m.pays[&pid].capitale;
        let case = m.voisins(cap).into_iter().find(|&v| m.cases[v].proprio == Some(pid) && m.cases[v].bat.is_none() && m.cases[v].terrain != T_MONTAGNE).unwrap();
        m.pays.get_mut(&pid).unwrap().res = [1.0e6; NB_RES];
        let cmd = json!({ "action": "construire", "case": case, "bat": "centrale_fusion" });
        assert!(commande(&mut m, &j, &cmd, &regles).is_err(), "sans reacteur : refuse");
        fab::ajouter(&mut m.pays.get_mut(&pid).unwrap().stock, "reacteur_fusion", 1.0);
        assert!(commande(&mut m, &j, &cmd, &regles).is_ok(), "avec reacteur : accepte");
        assert_eq!(fab::qte(&m.pays[&pid].stock, "reacteur_fusion"), 0.0, "reacteur consomme");
    }

    /// Trou noir : il reste et grossit petit a petit en avalant les terres.
    #[test]
    fn trou_noir_reste_et_grossit() {
        let regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        let mut m = Monde::generer(60, 40, 7);
        crate::essais::fonder(&mut m, 1, &regles);
        let pid = *m.pays.keys().next().unwrap();
        let cible = m.pays[&pid].capitale;
        frappe_speciale(&mut m, pid, "bombe_trou_noir", cible);
        assert_eq!(m.trous_noirs.len(), 1);
        assert!(m.rayon(cible, 3).iter().all(|&v| m.cases[v].terrain == T_NEANT), "la carte est detruite");
        // 5 minutes de jeu : une case de rayon en plus.
        for _ in 0..300 {
            trous_noirs(&mut m, 1.0);
        }
        assert!(m.trous_noirs[0].rayon >= 4.0 - 1e-6);
        assert!(m.rayon(cible, 4).iter().all(|&v| m.cases[v].proprio.is_none() && m.cases[v].terrain == T_NEANT));
        // Eternel : il survit meme a « Nouvelle carte ».
        let admin = Joueur { user_id: 1, nom: "Admin", admin: true, triche: false };
        commande(&mut m, &admin, &json!({ "action": "admin_nouvelle_carte" }), &regles).unwrap();
        assert_eq!(m.trous_noirs.len(), 1);
        assert!(m.rayon(cible, 4).iter().all(|&v| m.cases[v].proprio.is_none() && m.cases[v].terrain == T_NEANT));
    }
}
