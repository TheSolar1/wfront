// ══════════════════════════════════════════════════════════════════
// diplomatie.rs — Les relations entre nations
//
// - Accords commerciaux : les deux pays gagnent des credits chaque minute,
//   d'autant plus que leurs economies sont grandes. La guerre et l'embargo
//   les rompent.
// - Embargos : on affaiblit un pays sans lui faire la guerre.
// - Conseil mondial : une resolution a la fois, votee pendant 24 h.
// - Grands projets : un seul exemplaire de chaque au monde. Le premier qui
//   finit le garde ; prendre sa capitale, c'est prendre le projet.
// - Traites de paix : paix blanche, reparations ou restitution de terres.
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::jeu::Bilan;
use crate::monde::*;
use crate::strategie::{a_politique, compter, Ef, Mods};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Diplo {
    #[serde(default)]
    pub accords: Vec<Accord>,
    #[serde(default)]
    pub embargos: Vec<Embargo>,
    #[serde(default)]
    pub resolution: Option<Resolution>,
    /// Resolutions adoptees, en vigueur jusqu'a `fin`.
    #[serde(default)]
    pub lois: Vec<Loi>,
    /// Prochaine resolution possible, par nation (unix s).
    #[serde(default)]
    pub delais: BTreeMap<u32, i64>,
    #[serde(default)]
    pub chantiers: Vec<GrandChantier>,
    /// Projets acheves : id du projet -> nation qui le possede.
    #[serde(default)]
    pub projets: BTreeMap<String, u32>,
    /// Suzerains et vassaux (vassaux.rs).
    #[serde(default)]
    pub vassaux: Vec<crate::vassaux::Lien>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Accord {
    pub a: u32,
    pub b: u32,
    pub depuis: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Embargo {
    pub de: u32,
    pub contre: u32,
    pub depuis: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Resolution {
    pub genre: String,
    pub auteur: u32,
    #[serde(default)]
    pub cible: Option<u32>,
    pub fin: i64,
    /// Nation -> (pour, voix).
    pub votes: BTreeMap<u32, (bool, u32)>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Loi {
    pub genre: String,
    #[serde(default)]
    pub cible: Option<u32>,
    pub fin: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct GrandChantier {
    pub projet: String,
    pub pays: u32,
    pub debut: i64,
    pub credits: f64,
    pub minerais: f64,
}

// ── Accords commerciaux ───────────────────────────────────────────
/// Part de l'economie moyenne des deux pays, par minute.
const PART_COMMERCE: f64 = 0.06;

/// Nombre d'accords qu'une nation peut entretenir.
pub fn accords_max(p: &Pays) -> usize {
    2 + p.a("eco_commerce") as usize + p.a("dip_traites") as usize + 2 * p.a("eco_mondialisation") as usize
}

pub fn accords_de(m: &Monde, pid: u32) -> impl Iterator<Item = u32> + '_ {
    m.diplo.accords.iter().filter_map(move |x| if x.a == pid { Some(x.b) } else if x.b == pid { Some(x.a) } else { None })
}

pub fn ont_accord(m: &Monde, a: u32, b: u32) -> bool {
    accords_de(m, a).any(|x| x == b)
}

pub fn embargo(m: &Monde, de: u32, contre: u32) -> bool {
    m.diplo.embargos.iter().any(|e| e.de == de && e.contre == contre)
}

/// Gain (credits/min) d'un accord entre deux economies.
fn gain(m: &Monde, a: u32, b: u32, ra: f64, rb: f64) -> f64 {
    let allies = if m.meme_bloc(a, b) { 1.25 } else { 1.0 };
    PART_COMMERCE * (ra.max(0.0) * rb.max(0.0)).sqrt() * allies
}

/// Ajoute les revenus des accords aux bilans (apres le calcul de chacun).
pub fn commerce(m: &Monde, bl: &mut HashMap<u32, Bilan>) {
    if m.diplo.accords.is_empty() {
        return;
    }
    let base: HashMap<u32, f64> = bl.iter().map(|(&k, b)| (k, b.prod[CR])).collect();
    for x in &m.diplo.accords {
        let (Some(&ra), Some(&rb)) = (base.get(&x.a), base.get(&x.b)) else { continue };
        // Ports bloques : l'accord ne rapporte plus rien (marine.rs).
        if crate::marine::bloque(m, x.a).is_some() || crate::marine::bloque(m, x.b).is_some() {
            continue;
        }
        let g = gain(m, x.a, x.b, ra, rb);
        for (moi, autre) in [(x.a, x.b), (x.b, x.a)] {
            let b = bl.get_mut(&moi).unwrap();
            let v = g * Mods::f(b.mods.commerce);
            b.commerce += v;
            b.partenaires.push((autre, v));
            b.prod[CR] += v;
        }
    }
}

/// Rompt l'accord entre deux nations (true s'il existait).
fn rompre(m: &mut Monde, a: u32, b: u32) -> bool {
    let n = m.diplo.accords.len();
    m.diplo.accords.retain(|x| !((x.a == a && x.b == b) || (x.a == b && x.b == a)));
    m.diplo.accords.len() != n
}

/// La guerre eclate : plus d'accord commercial.
pub fn guerre(m: &mut Monde, a: u32, b: u32) {
    if rompre(m, a, b) {
        let (na, nb) = (m.nom_pays(a), m.nom_pays(b));
        m.evenement(Some(a), "diplomatie", format!("La guerre met fin à votre accord commercial avec {}.", nb), None);
        m.evenement(Some(b), "diplomatie", format!("La guerre met fin à votre accord commercial avec {}.", na), None);
    }
}

/// Verifie qu'un accord est possible (a la proposition et a la signature).
pub fn accord_possible(m: &Monde, de: u32, a: u32) -> Result<(), String> {
    if m.en_guerre(de, a) {
        return Err("Faites d'abord la paix.".into());
    }
    if ont_accord(m, de, a) {
        return Err("Vous avez déjà un accord commercial.".into());
    }
    if embargo(m, de, a) || embargo(m, a, de) {
        return Err("Un embargo bloque le commerce entre vos deux pays.".into());
    }
    for x in [de, a] {
        let p = m.pays.get(&x).ok_or("Pays introuvable.")?;
        if accords_de(m, x).count() >= accords_max(p) {
            return Err(format!("{} a déjà tous les accords commerciaux possibles ({}).", p.nom, accords_max(p)));
        }
    }
    Ok(())
}

pub fn signer_accord(m: &mut Monde, de: u32, a: u32) -> Result<String, String> {
    accord_possible(m, de, a)?;
    m.diplo.accords.push(Accord { a: de, b: a, depuis: chrono::Utc::now().timestamp() });
    for x in [de, a] {
        compter(m.pays.get_mut(&x).unwrap(), "accords", 1.0);
    }
    let (n1, n2) = (m.nom_pays(de), m.nom_pays(a));
    m.evenement(None, "diplomatie", format!("{} et {} signent un accord commercial.", n1, n2), None);
    Ok("Accord commercial signé : vos deux pays gagnent des crédits chaque minute.".into())
}

// ── Conseil mondial ───────────────────────────────────────────────
#[derive(Serialize)]
pub struct ResolutionDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub desc: &'static str,
    /// Vise une nation precise.
    pub cible: bool,
    pub jours: i64,
}

pub const RESOLUTIONS: &[ResolutionDef] = &[
    ResolutionDef { id: "sanctions", nom: "Sanctions économiques", icone: "ban", cible: true, jours: 3, desc: "Le pays visé perd 15 % de ses crédits et la moitié de son commerce." },
    ResolutionDef { id: "casques_bleus", nom: "Casques bleus", icone: "helmet-un", cible: true, jours: 3, desc: "Le pays visé est protégé par une force internationale : +25 % en défense." },
    ResolutionDef { id: "treve", nom: "Trêve mondiale", icone: "dove", cible: false, jours: 2, desc: "Personne ne peut déclarer de nouvelle guerre." },
    ResolutionDef { id: "anti_nucleaire", nom: "Interdiction de l'arme nucléaire", icone: "radiation", cible: false, jours: 7, desc: "Qui tire une arme nucléaire est sanctionné pendant 5 jours et perd toute son influence." },
    ResolutionDef { id: "commerce", nom: "Sommet du commerce", icone: "scale-balanced", cible: false, jours: 3, desc: "Tous les accords commerciaux rapportent 50 % de plus." },
    ResolutionDef { id: "science", nom: "Coopération scientifique", icone: "microscope", cible: false, jours: 3, desc: "Toutes les nations cherchent 12 % plus vite." },
    ResolutionDef { id: "solidarite", nom: "Fonds de solidarité", icone: "hand-holding-heart", cible: false, jours: 3, desc: "Les nations moins peuplées que la moyenne gagnent 15 % de crédits en plus, les autres en perdent 4 %." },
];

pub const COUT_RESOLUTION: f64 = 80.0;
pub const DUREE_VOTE: i64 = 24 * 3600;
const DELAI_RESOLUTION: i64 = 48 * 3600;

fn resolution(id: &str) -> Option<&'static ResolutionDef> {
    RESOLUTIONS.iter().find(|r| r.id == id)
}

/// Voix d'une nation au Conseil : une pour chacun, puis la diplomatie.
pub fn voix(p: &Pays, b: &Bilan) -> u32 {
    1 + (b.n("ambassade") / 2.0).min(4.0) as u32 + (p.influence / 200.0).min(4.0) as u32 + if p.a("dip_onu") { 3 } else { 0 }
}

pub fn loi(m: &Monde, genre: &str) -> bool {
    let maint = chrono::Utc::now().timestamp();
    m.diplo.lois.iter().any(|l| l.genre == genre && l.fin > maint)
}

/// Tir nucleaire : si l'arme est interdite, le tireur est mis au ban.
pub fn tir_nucleaire(m: &mut Monde, pid: u32) {
    if !loi(m, "anti_nucleaire") {
        return;
    }
    let fin = chrono::Utc::now().timestamp() + 5 * 86_400;
    m.diplo.lois.push(Loi { genre: "sanctions".into(), cible: Some(pid), fin });
    if let Some(p) = m.pays.get_mut(&pid) {
        p.influence = 0.0;
    }
    let nom = m.nom_pays(pid);
    m.evenement(None, "diplomatie", format!("{} a violé l'interdiction de l'arme nucléaire : sanctions mondiales pendant 5 jours.", nom), None);
}

fn depouiller(m: &mut Monde, maint: i64) {
    let Some(r) = &m.diplo.resolution else { return };
    // Tout le monde a vote : inutile d'attendre.
    let actifs = m.pays.values().filter(|p| !p.elimine).count();
    if r.fin > maint && r.votes.len() < actifs.max(2) {
        return;
    }
    let r = m.diplo.resolution.take().unwrap();
    let Some(d) = resolution(&r.genre) else { return };
    let pour: u32 = r.votes.values().filter(|v| v.0).map(|v| v.1).sum();
    let contre: u32 = r.votes.values().filter(|v| !v.0).map(|v| v.1).sum();
    let sur = r.cible.map(|c| format!(" ({})", m.nom_pays(c))).unwrap_or_default();
    if r.votes.len() >= 2 && pour > contre {
        m.diplo.lois.push(Loi { genre: r.genre.clone(), cible: r.cible, fin: maint + d.jours * 86_400 });
        m.evenement(None, "diplomatie", format!("Conseil mondial : « {} »{} adoptée par {} voix contre {}, pour {} jours.", d.nom, sur, pour, contre, d.jours), None);
    } else {
        let pourquoi = if r.votes.len() < 2 { "faute de votants".to_string() } else { format!("par {} voix contre {}", contre, pour) };
        m.evenement(None, "diplomatie", format!("Conseil mondial : « {} »{} rejetée {}.", d.nom, sur, pourquoi), None);
    }
}

// ── Grands projets ────────────────────────────────────────────────
#[derive(Serialize)]
pub struct ProjetDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub desc: &'static str,
    pub tech: &'static str,
    pub credits: f64,
    pub minerais: f64,
    /// Duree minimale du chantier (jours reels).
    pub jours: f64,
    pub effets: &'static [Ef],
}

pub const PROJETS: &[ProjetDef] = &[
    ProjetDef { id: "canal", nom: "Grand Canal", icone: "water", desc: "Le raccourci que tous les cargos du monde empruntent.", tech: "eco_commerce", credits: 400_000.0, minerais: 25_000.0, jours: 2.0, effets: &[("commerce", 0.50), ("credits", 0.03)] },
    ProjetDef { id: "tour", nom: "Tour monumentale", icone: "monument", desc: "On la voit de partout, et on vient de partout pour la voir.", tech: "", credits: 300_000.0, minerais: 30_000.0, jours: 2.0, effets: &[("influence", 0.20), ("opinion", 4.0)] },
    ProjetDef { id: "reseau", nom: "Réseau à grande vitesse", icone: "train", desc: "Des trains à 400 km/h d'un bout à l'autre du pays.", tech: "ind_extraction", credits: 700_000.0, minerais: 45_000.0, jours: 3.0, effets: &[("vitesse", 0.15), ("credits", 0.04)] },
    ProjetDef { id: "hopital", nom: "Hôpital international", icone: "hospital", desc: "Les meilleurs médecins de la planète.", tech: "eco_sante", credits: 600_000.0, minerais: 25_000.0, jours: 3.0, effets: &[("croissance", 0.25), ("opinion", 5.0)] },
    ProjetDef { id: "bourse", nom: "Bourse mondiale", icone: "building-columns", desc: "Le cœur de la finance bat chez vous.", tech: "eco_banque", credits: 1_200_000.0, minerais: 20_000.0, jours: 4.0, effets: &[("credits", 0.12)] },
    ProjetDef { id: "ligne", nom: "Ligne fortifiée", icone: "chess-rook", desc: "Bunkers, tunnels et canons tout le long des frontières.", tech: "mil_artillerie", credits: 900_000.0, minerais: 70_000.0, jours: 4.0, effets: &[("defense", 0.12)] },
    ProjetDef { id: "arsenal", nom: "Arsenal de la nation", icone: "industry", desc: "Une ville entière dédiée à l'armement.", tech: "mil_blindes_lourds", credits: 1_100_000.0, minerais: 80_000.0, jours: 4.0, effets: &[("entretien", -0.15), ("troupes", 0.10), ("attaque", 0.05)] },
    ProjetDef { id: "collisionneur", nom: "Grand collisionneur", icone: "atom", desc: "27 kilomètres d'anneau pour comprendre la matière.", tech: "ind_electronique", credits: 1_500_000.0, minerais: 60_000.0, jours: 5.0, effets: &[("recherche", 0.15)] },
    ProjetDef { id: "station", nom: "Station spatiale", icone: "satellite", desc: "Le drapeau de votre pays, 400 kilomètres au-dessus des autres.", tech: "ind_robotisation", credits: 3_000_000.0, minerais: 120_000.0, jours: 7.0, effets: &[("recherche", 0.10), ("influence", 0.20), ("opinion", 4.0)] },
];

pub fn projet(id: &str) -> Option<&'static ProjetDef> {
    PROJETS.iter().find(|x| x.id == id)
}

/// Avancement (0 a 1) : l'argent, les minerais et le temps comptent tous.
fn avancement(c: &GrandChantier, d: &ProjetDef, maint: i64) -> f64 {
    let temps = (maint - c.debut) as f64 / (d.jours * 86_400.0);
    (c.credits / d.credits).min(c.minerais / d.minerais).min(temps).clamp(0.0, 1.0)
}

/// La capitale d'une nation tombe : le vainqueur emporte un grand projet.
pub fn capitale_prise(m: &mut Monde, vainqueur: u32, vaincu: u32) {
    let Some(id) = m.diplo.projets.iter().find(|(_, &p)| p == vaincu).map(|(k, _)| k.clone()) else { return };
    m.diplo.projets.insert(id.clone(), vainqueur);
    let (na, nb) = (m.nom_pays(vainqueur), m.nom_pays(vaincu));
    let quoi = projet(&id).map(|d| d.nom).unwrap_or("?");
    m.evenement(None, "guerre", format!("{} s'empare d'un grand projet de {} : {}.", na, nb, quoi), None);
}

/// Une nation disparait : ses accords, votes et projets aussi.
pub fn oublier(m: &mut Monde, pid: u32) {
    m.diplo.accords.retain(|x| x.a != pid && x.b != pid);
    m.diplo.embargos.retain(|x| x.de != pid && x.contre != pid);
    m.diplo.lois.retain(|x| x.cible != Some(pid));
    m.diplo.chantiers.retain(|x| x.pays != pid);
    m.diplo.projets.retain(|_, p| *p != pid);
    m.diplo.delais.remove(&pid);
    m.diplo.vassaux.retain(|l| l.suzerain != pid && l.vassal != pid);
    if let Some(r) = &mut m.diplo.resolution {
        r.votes.remove(&pid);
        if r.auteur == pid || r.cible == Some(pid) {
            m.diplo.resolution = None;
        }
    }
}

// ── Bonus et malus ────────────────────────────────────────────────
pub fn mods(m: &Monde, p: &Pays, o: &mut Mods, maint: i64) {
    for (id, &a) in &m.diplo.projets {
        if a == p.id {
            if let Some(d) = projet(id) {
                for &(g, v) in d.effets {
                    o.ajoute(g, v, d.nom);
                }
            }
        }
    }
    if crate::marine::bloque(m, p.id).is_some() {
        o.ajoute("opinion", crate::marine::OPINION, "Blocus maritime");
    }
    // Embargos subis : 4 % de credits chacun (20 % au plus), 1 % pour qui l'impose.
    let subis = m.diplo.embargos.iter().filter(|e| e.contre == p.id).count() as f64;
    let imposes = m.diplo.embargos.iter().filter(|e| e.de == p.id).count() as f64;
    o.credits -= (0.04 * subis).min(0.20) + 0.01 * imposes;
    for l in m.diplo.lois.iter().filter(|l| l.fin > maint) {
        let moi = l.cible == Some(p.id);
        match l.genre.as_str() {
            "sanctions" if moi => {
                o.credits -= 0.15;
                o.commerce -= 0.50;
            }
            "casques_bleus" if moi => o.defense += 0.25,
            "commerce" => o.commerce += 0.50,
            "science" => o.recherche += 0.12,
            "solidarite" => {
                // Compare a la population moyenne des nations.
                let vivants = m.pays.values().filter(|x| !x.elimine);
                let (n, somme) = vivants.fold((0.0f64, 0.0f64), |(n, s), x| (n + 1.0, s + x.pop));
                o.credits += if p.pop < somme / n.max(1.0) { 0.15 } else { -0.04 };
            }
            _ => {}
        }
    }
    // Lassitude : une guerre qui s'eternise pese sur le moral.
    let jours: f64 = m
        .relations
        .iter()
        .filter(|(k, r)| r.etat == Etat::Guerre && r.depuis > 0 && k.split('-').any(|x| x.parse() == Ok(p.id)))
        .map(|(_, r)| (maint - r.depuis) as f64 / 86_400.0)
        .fold(0.0, f64::max);
    if jours > 2.0 {
        o.ajoute("opinion", -((jours - 2.0) * 1.5).min(12.0), "Lassitude de la guerre");
    }
}

// ── Traites de paix ───────────────────────────────────────────────
// Clauses d'un traite. `de` est l'auteur de la proposition :
// - blanche : rien ;
// - paie : l'auteur verse `montant` credits ;
// - exige : l'autre verse `montant` credits ;
// - rend : l'auteur rend a l'autre ses provinces d'origine ;
// - recupere : l'autre rend a l'auteur ses provinces d'origine ;
// - vassalise : l'autre capitule et devient vassal de l'auteur ;
// - soumet : l'auteur capitule et devient vassal de l'autre.
//
/// Treve apres une paix : pas de nouvelle guerre entre les deux.
pub const TREVE: i64 = 24 * 3600;

pub fn clause_valide(m: &Monde, de: u32, a: u32, clause: &str, montant: f64) -> Result<(), String> {
    match clause {
        "blanche" => Ok(()),
        "paie" | "exige" => {
            if !montant.is_finite() || montant < 1.0 {
                return Err("Indiquez le montant des réparations.".into());
            }
            if clause == "paie" && m.pays.get(&de).map(|p| p.res[CR] < montant).unwrap_or(true) {
                return Err("Vous n'avez pas cette somme.".into());
            }
            Ok(())
        }
        "rend" | "recupere" => {
            let (occupant, origine) = if clause == "rend" { (de, a) } else { (a, de) };
            if a_rendre(m, occupant, origine).is_empty() {
                return Err("Aucune province d'origine à restituer.".into());
            }
            Ok(())
        }
        "vassalise" => crate::vassaux::possible(m, de, a),
        "soumet" => crate::vassaux::possible(m, a, de),
        _ => Err("Clause inconnue.".into()),
    }
}

/// Provinces tenues par `occupant` qui appartiennent au vrai pays de `origine`.
fn a_rendre(m: &Monde, occupant: u32, origine: u32) -> Vec<usize> {
    let k = m.pays.get(&origine).map(|p| p.pays_reel).unwrap_or(0);
    if !m.monde_reel || k == 0 || m.regions.is_empty() {
        return vec![];
    }
    let cap = m.pays.get(&occupant).map(|p| p.capitale);
    (0..m.cases.len()).filter(|&i| m.regions[i] == k && m.cases[i].proprio == Some(occupant) && Some(i) != cap).collect()
}

/// Applique les clauses au moment de la signature.
pub fn appliquer_clause(m: &mut Monde, de: u32, a: u32, clause: &str, montant: f64) -> Result<String, String> {
    clause_valide(m, de, a, clause, montant)?;
    match clause {
        "paie" | "exige" => {
            let (paye, recoit) = if clause == "paie" { (de, a) } else { (a, de) };
            if m.pays[&paye].res[CR] < montant {
                return Err(format!("Il faut {} crédits pour payer ces réparations.", montant.round()));
            }
            m.pays.get_mut(&paye).unwrap().res[CR] -= montant;
            m.pays.get_mut(&recoit).unwrap().res[CR] += montant;
            Ok(format!(" {} verse {} crédits de réparations.", m.nom_pays(paye), montant.round()))
        }
        "rend" | "recupere" => {
            let (occupant, origine) = if clause == "rend" { (de, a) } else { (a, de) };
            let cases = a_rendre(m, occupant, origine);
            for &i in &cases {
                m.cases[i].proprio = Some(origine);
                m.occupations.remove(&i);
                m.toucher(i);
                if let Some(p) = m.pays.get_mut(&occupant) {
                    p.chantiers.retain(|c| c.case != i);
                    p.productions.retain(|c| c.case != i);
                    p.lanceurs.retain(|l| l.case != i);
                }
            }
            Ok(format!(" {} rend {} provinces à {}.", m.nom_pays(occupant), cases.len(), m.nom_pays(origine)))
        }
        "vassalise" => crate::vassaux::soumettre(m, de, a),
        "soumet" => crate::vassaux::soumettre(m, a, de),
        _ => Ok(String::new()),
    }
}

// ── Au fil du temps ───────────────────────────────────────────────
pub fn evoluer(m: &mut Monde, dt: f64) {
    if (m.temps / 5.0).floor() == ((m.temps - dt) / 5.0).floor() {
        return;
    }
    let maint = chrono::Utc::now().timestamp();
    let finies: Vec<Loi> = m.diplo.lois.iter().filter(|l| l.fin <= maint).cloned().collect();
    if !finies.is_empty() {
        m.diplo.lois.retain(|l| l.fin > maint);
        for l in finies {
            if let Some(d) = resolution(&l.genre) {
                let sur = l.cible.map(|c| format!(" ({})", m.nom_pays(c))).unwrap_or_default();
                m.evenement(None, "diplomatie", format!("Conseil mondial : « {} »{} arrive à son terme.", d.nom, sur), None);
            }
        }
    }
    depouiller(m, maint);
    // Grands projets : le premier fini l'emporte.
    let mut finis: Vec<(String, u32, i64)> = m
        .diplo
        .chantiers
        .iter()
        .filter_map(|c| projet(&c.projet).filter(|d| avancement(c, d, maint) >= 1.0).map(|_| (c.projet.clone(), c.pays, c.debut)))
        .collect();
    finis.sort_by_key(|x| x.2);
    for (id, pid, _) in finis {
        if m.diplo.projets.contains_key(&id) {
            continue;
        }
        let d = projet(&id).unwrap();
        m.diplo.projets.insert(id.clone(), pid);
        let perdants: Vec<GrandChantier> = m.diplo.chantiers.iter().filter(|c| c.projet == id && c.pays != pid).cloned().collect();
        m.diplo.chantiers.retain(|c| c.projet != id);
        for c in perdants {
            if let Some(p) = m.pays.get_mut(&c.pays) {
                p.res[CR] += (c.credits * 0.7).floor();
                p.res[ME] += (c.minerais * 0.7).floor();
            }
            m.evenement(Some(c.pays), "alerte", format!("{} : une autre nation a fini avant vous. 70 % de vos dépenses sont récupérées.", d.nom), None);
        }
        if let Some(p) = m.pays.get_mut(&pid) {
            compter(p, "projets", 1.0);
        }
        let nom = m.nom_pays(pid);
        m.evenement(None, "annonce", format!("{} achève un grand projet mondial : {}.", nom, d.nom), m.pays.get(&pid).map(|p| p.capitale));
    }
}

// ── Ordres du joueur ──────────────────────────────────────────────
pub fn commande(m: &mut Monde, pid: u32, b: &Bilan, cmd: &Value) -> Result<String, String> {
    let maint = chrono::Utc::now().timestamp();
    let id = cmd.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let cible = cmd.get("pays").and_then(|v| v.as_u64()).map(|x| x as u32);
    let autre = |m: &Monde| -> Result<u32, String> {
        let c = cible.ok_or("Pays manquant.")?;
        if c == pid || !m.pays.get(&c).map(|p| !p.elimine).unwrap_or(false) {
            return Err("Pays invalide.".into());
        }
        Ok(c)
    };
    match cmd.get("action").and_then(|v| v.as_str()).unwrap_or("") {
        "accord_rompre" => {
            let c = autre(m)?;
            if !ont_accord(m, pid, c) {
                return Err("Aucun accord commercial avec ce pays.".into());
            }
            let p = m.pays.get_mut(&pid).unwrap();
            if p.influence < 5.0 {
                return Err("Rompre un accord coûte 5 d'influence.".into());
            }
            p.influence -= 5.0;
            rompre(m, pid, c);
            let nom = m.nom_pays(pid);
            m.evenement(Some(c), "diplomatie", format!("{} met fin à votre accord commercial.", nom), None);
            Ok("Accord commercial rompu.".into())
        }
        "embargo" => {
            let c = autre(m)?;
            if embargo(m, pid, c) {
                m.diplo.embargos.retain(|e| !(e.de == pid && e.contre == c));
                let (na, nb) = (m.nom_pays(pid), m.nom_pays(c));
                m.evenement(None, "diplomatie", format!("{} lève son embargo contre {}.", na, nb), None);
                return Ok("Embargo levé.".into());
            }
            if m.meme_bloc(pid, c) {
                return Err("Pas d'embargo contre un allié.".into());
            }
            let p = m.pays.get_mut(&pid).unwrap();
            if p.influence < 25.0 {
                return Err("Décréter un embargo coûte 25 d'influence.".into());
            }
            p.influence -= 25.0;
            rompre(m, pid, c);
            m.propositions.retain(|x| !(x.genre == "commerce" && ((x.de == pid && x.a == c) || (x.de == c && x.a == pid))));
            m.diplo.embargos.push(Embargo { de: pid, contre: c, depuis: maint });
            let (na, nb) = (m.nom_pays(pid), m.nom_pays(c));
            m.evenement(None, "diplomatie", format!("{} décrète un embargo contre {}.", na, nb), None);
            Ok("Embargo décrété : ce pays perd 4 % de ses crédits, vous 1 %.".into())
        }
        "resolution" => {
            let d = resolution(&id).ok_or("Résolution inconnue.")?;
            if m.diplo.resolution.is_some() {
                return Err("Le Conseil vote déjà une résolution : attendez le résultat.".into());
            }
            let reste = m.diplo.delais.get(&pid).copied().unwrap_or(0) - maint;
            if reste > 0 {
                return Err(format!("Vous pourrez proposer une nouvelle résolution dans {} h.", reste / 3600 + 1));
            }
            let c = if d.cible {
                let c = cible.ok_or("Choisissez le pays visé.")?;
                if !m.pays.get(&c).map(|p| !p.elimine).unwrap_or(false) || (c == pid && d.id == "sanctions") {
                    return Err("Pays invalide.".into());
                }
                Some(c)
            } else {
                None
            };
            if m.diplo.lois.iter().any(|l| l.genre == d.id && l.cible == c && l.fin > maint) {
                return Err("Cette résolution est déjà en vigueur.".into());
            }
            let p = m.pays.get_mut(&pid).unwrap();
            if p.influence < COUT_RESOLUTION {
                return Err(format!("Saisir le Conseil mondial coûte {} d'influence.", COUT_RESOLUTION));
            }
            let v = voix(p, b);
            p.influence -= COUT_RESOLUTION;
            compter(p, "votes", 1.0);
            m.diplo.delais.insert(pid, maint + DELAI_RESOLUTION);
            m.diplo.resolution = Some(Resolution { genre: d.id.into(), auteur: pid, cible: c, fin: maint + DUREE_VOTE, votes: [(pid, (true, v))].into_iter().collect() });
            let nom = m.nom_pays(pid);
            let sur = c.map(|c| format!(" visant {}", m.nom_pays(c))).unwrap_or_default();
            m.evenement(None, "annonce", format!("Conseil mondial : {} propose « {} »{}. Vote ouvert 24 h.", nom, d.nom, sur), None);
            Ok("Résolution déposée : les autres nations votent.".into())
        }
        "voter" => {
            let pour = cmd.get("pour").and_then(|v| v.as_bool()).ok_or("Vote manquant.")?;
            let v = voix(&m.pays[&pid], b);
            let r = m.diplo.resolution.as_mut().ok_or("Aucun vote en cours.")?;
            let nouveau = r.votes.insert(pid, (pour, v)).is_none();
            if nouveau {
                compter(m.pays.get_mut(&pid).unwrap(), "votes", 1.0);
            }
            Ok(format!("Vote enregistré : {} ({} voix).", if pour { "pour" } else { "contre" }, v))
        }
        "projet" => {
            let d = projet(&id).ok_or("Projet inconnu.")?;
            if m.diplo.projets.contains_key(&id) {
                return Err("Ce projet existe déjà : il n'y en a qu'un au monde.".into());
            }
            let p = &m.pays[&pid];
            if !d.tech.is_empty() && !p.a(d.tech) {
                return Err(format!("Technologie requise : {}.", tech(d.tech).map(|t| t.nom).unwrap_or("?")));
            }
            let part = cmd.get("part").and_then(|v| v.as_f64()).filter(|x| x.is_finite()).unwrap_or(0.5).clamp(0.01, 1.0);
            let pos = m.diplo.chantiers.iter().position(|c| c.pays == pid && c.projet == id);
            if pos.is_none() && m.diplo.chantiers.iter().any(|c| c.pays == pid) {
                return Err("Un seul grand projet à la fois : finissez ou abandonnez l'autre.".into());
            }
            let (dc, dm) = pos.map(|k| (m.diplo.chantiers[k].credits, m.diplo.chantiers[k].minerais)).unwrap_or((0.0, 0.0));
            let c = (p.res[CR] * part).min(d.credits - dc).max(0.0).floor();
            let me = (p.res[ME] * part).min(d.minerais - dm).max(0.0).floor();
            if c < 1.0 && me < 1.0 {
                return Err(if dc >= d.credits && dm >= d.minerais { "Tout est payé : il ne reste qu'à attendre la fin des travaux.".into() } else { "Vos caisses sont vides.".into() });
            }
            if pos.is_none() && c < d.credits * 0.02 {
                return Err(format!("Il faut au moins {} crédits pour ouvrir le chantier.", (d.credits * 0.02).round()));
            }
            let p = m.pays.get_mut(&pid).unwrap();
            p.res[CR] -= c;
            p.res[ME] -= me;
            match pos {
                Some(k) => {
                    m.diplo.chantiers[k].credits += c;
                    m.diplo.chantiers[k].minerais += me;
                    Ok(format!("{} crédits et {} minerais investis dans {}.", c, me, d.nom))
                }
                None => {
                    m.diplo.chantiers.push(GrandChantier { projet: id, pays: pid, debut: maint, credits: c, minerais: me });
                    let nom = m.nom_pays(pid);
                    m.evenement(None, "annonce", format!("{} se lance dans un grand projet mondial : {}. Qui finira le premier ?", nom, d.nom), None);
                    Ok(format!("Chantier ouvert : {}.", d.nom))
                }
            }
        }
        "projet_abandonner" => {
            let k = m.diplo.chantiers.iter().position(|c| c.pays == pid && c.projet == id).ok_or("Aucun chantier de ce projet.")?;
            let c = m.diplo.chantiers.remove(k);
            let p = m.pays.get_mut(&pid).unwrap();
            p.res[CR] += (c.credits * 0.7).floor();
            p.res[ME] += (c.minerais * 0.7).floor();
            Ok("Grand projet abandonné : 70 % des dépenses récupérées.".into())
        }
        _ => Err("Ordre inconnu.".into()),
    }
}

/// Neutralite : la nation a renonce a declarer des guerres.
pub fn guerre_interdite(m: &Monde, pid: u32) -> Option<String> {
    if m.pays.get(&pid).map(|p| a_politique(p, "neutralite")).unwrap_or(false) {
        return Some("Votre politique de neutralité vous interdit de déclarer une guerre (menu Stratégie).".into());
    }
    if loi(m, "treve") {
        return Some("Trêve mondiale : le Conseil interdit toute nouvelle guerre pour l'instant.".into());
    }
    None
}

pub fn defs() -> Value {
    json!({
        "resolutions": RESOLUTIONS,
        "projets": PROJETS,
        "cout_resolution": COUT_RESOLUTION,
    })
}

/// Etat public (le meme pour tous).
pub fn vue(m: &Monde) -> Value {
    let maint = chrono::Utc::now().timestamp();
    json!({
        "accords": m.diplo.accords,
        "embargos": m.diplo.embargos,
        "resolution": m.diplo.resolution,
        "lois": m.diplo.lois,
        "projets": m.diplo.projets,
        "vassaux": m.diplo.vassaux,
        "chantiers": m.diplo.chantiers.iter().filter_map(|c| projet(&c.projet).map(|d| json!({
            "projet": c.projet, "pays": c.pays, "debut": c.debut, "credits": c.credits, "minerais": c.minerais, "p": avancement(c, d, maint),
        }))).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, joueur, BASE_ID};
    use crate::jeu::{self, Regles};

    const REGLES: Regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };

    fn monde() -> (Monde, u32, u32) {
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 2, &REGLES);
        let a = jeu::pays_du_joueur(&m, BASE_ID).unwrap();
        let b = jeu::pays_du_joueur(&m, BASE_ID - 1).unwrap();
        for p in m.pays.values_mut() {
            p.influence = 500.0;
        }
        (m, a, b)
    }

    fn cmd(m: &mut Monde, qui: i64, v: Value) -> Result<String, String> {
        jeu::commande(m, &joueur(BASE_ID - qui), &v, &REGLES)
    }

    #[test]
    fn accord_commercial_embargo_et_guerre() {
        let (mut m, a, b) = monde();
        let avant = jeu::bilans(&m)[&a].prod[CR];
        cmd(&mut m, 0, json!({"action": "proposer", "pays": b, "genre": "commerce"})).unwrap();
        cmd(&mut m, 1, json!({"action": "repondre", "pays": a, "genre": "commerce", "accepte": true})).unwrap();
        let bl = jeu::bilans(&m);
        assert!(bl[&a].commerce > 1.0 && (bl[&a].prod[CR] - avant - bl[&a].commerce).abs() < 1e-6);
        // Embargo : l'accord tombe, la cible perd des credits.
        cmd(&mut m, 1, json!({"action": "embargo", "pays": a})).unwrap();
        let bl = jeu::bilans(&m);
        assert_eq!(bl[&a].commerce, 0.0);
        assert!(bl[&a].prod[CR] < avant);
        assert!(cmd(&mut m, 0, json!({"action": "proposer", "pays": b, "genre": "commerce"})).is_err());
        cmd(&mut m, 1, json!({"action": "embargo", "pays": a})).unwrap();
        assert!((jeu::bilans(&m)[&a].prod[CR] - avant).abs() < 1e-6, "embargo leve");
        // La guerre rompt l'accord.
        signer_accord(&mut m, a, b).unwrap();
        cmd(&mut m, 0, json!({"action": "guerre", "pays": b})).unwrap();
        assert!(!ont_accord(&m, a, b));
    }

    #[test]
    fn conseil_mondial() {
        let (mut m, a, b) = monde();
        cmd(&mut m, 0, json!({"action": "resolution", "id": "treve"})).unwrap();
        assert!(cmd(&mut m, 1, json!({"action": "resolution", "id": "science"})).is_err(), "un vote a la fois");
        cmd(&mut m, 1, json!({"action": "voter", "pour": true})).unwrap();
        for _ in 0..6 {
            jeu::tick(&mut m, 1.0);
        }
        assert!(loi(&m, "treve"), "tout le monde a vote : adoptee aussitot");
        assert!(cmd(&mut m, 0, json!({"action": "guerre", "pays": b})).is_err());
        // Interdiction nucleaire : le tireur est sanctionne.
        m.diplo.lois.push(Loi { genre: "anti_nucleaire".into(), cible: None, fin: i64::MAX / 2 });
        tir_nucleaire(&mut m, a);
        assert_eq!(m.pays[&a].influence, 0.0);
        assert!(crate::strategie::mods(&m, &m.pays[&a]).credits <= -0.15);
    }

    #[test]
    fn grand_projet_unique() {
        let (mut m, a, b) = monde();
        for p in m.pays.values_mut() {
            p.res[CR] = 1.0e7;
            p.res[ME] = 1.0e6;
        }
        cmd(&mut m, 0, json!({"action": "projet", "id": "tour", "part": 1.0})).unwrap();
        cmd(&mut m, 1, json!({"action": "projet", "id": "tour", "part": 0.02})).unwrap();
        assert!(cmd(&mut m, 0, json!({"action": "projet", "id": "canal"})).is_err(), "un seul a la fois");
        m.diplo.chantiers.iter_mut().for_each(|c| c.debut -= 10 * 86_400);
        for _ in 0..6 {
            jeu::tick(&mut m, 1.0);
        }
        assert_eq!(m.diplo.projets.get("tour"), Some(&a));
        assert!(m.diplo.chantiers.is_empty(), "l'autre chantier est rembourse");
        assert!((crate::strategie::mods(&m, &m.pays[&a]).influence - 0.20).abs() < 1e-9);
        capitale_prise(&mut m, b, a);
        assert_eq!(m.diplo.projets.get("tour"), Some(&b));
    }

    #[test]
    fn paix_avec_reparations_et_treve() {
        let (mut m, a, b) = monde();
        cmd(&mut m, 0, json!({"action": "guerre", "pays": b})).unwrap();
        m.pays.get_mut(&a).unwrap().res[CR] = 0.0;
        m.pays.get_mut(&b).unwrap().res[CR] = 900.0;
        cmd(&mut m, 0, json!({"action": "proposer", "pays": b, "genre": "paix", "clause": "exige", "montant": 1000})).unwrap();
        assert!(cmd(&mut m, 1, json!({"action": "repondre", "pays": a, "genre": "paix", "accepte": true})).is_err(), "pas assez de credits");
        assert!(m.en_guerre(a, b));
        m.pays.get_mut(&b).unwrap().res[CR] = 5000.0;
        cmd(&mut m, 1, json!({"action": "repondre", "pays": a, "genre": "paix", "accepte": true})).unwrap();
        assert!(!m.en_guerre(a, b));
        assert_eq!(m.pays[&a].res[CR], 1000.0);
        assert!(cmd(&mut m, 0, json!({"action": "guerre", "pays": b})).is_err(), "treve de 24 h");
    }
}
