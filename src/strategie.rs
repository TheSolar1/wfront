// ══════════════════════════════════════════════════════════════════
// strategie.rs — Les grands choix d'un dirigeant
//
// - Politiques nationales : une par domaine, un nombre d'emplacements
//   limite, des avantages ET des inconvenients, un delai pour changer.
// - Decisions : toutes les quelques heures, un evenement demande un choix
//   (greve, seisme, investisseur...). Sans reponse, le choix par defaut
//   s'applique : un joueur absent n'est jamais bloque ni ruine.
// - Missions du jour (3) et ambition nationale (3 paliers permanents).
// - Medailles.
//
// Tout passe par `Mods` : des bonus et malus additionnes, lus par
// jeu::bilans, armee::forces et opinion::cible.
// ══════════════════════════════════════════════════════════════════

use crate::defs::*;
use crate::jeu::Bilan;
use crate::monde::*;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

/// (genre, valeur). Genres durables : credits, minerais, vitesse, recherche,
/// influence, croissance, troupes, attaque, defense, entretien, commerce
/// (parts : 0.1 = +10 %) et opinion (points).
pub type Ef = (&'static str, f64);

/// Bonus et malus en cours d'une nation.
#[derive(Default, Clone, Debug, Serialize)]
pub struct Mods {
    pub credits: f64,
    pub minerais: f64,
    pub vitesse: f64,
    pub recherche: f64,
    pub influence: f64,
    pub croissance: f64,
    pub troupes: f64,
    pub attaque: f64,
    pub defense: f64,
    pub entretien: f64,
    pub commerce: f64,
    /// Causes nommees, pour le detail de l'opinion.
    pub opinion: Vec<(String, f64)>,
}

impl Mods {
    pub fn ajoute(&mut self, genre: &str, v: f64, source: &str) {
        match genre {
            "credits" => self.credits += v,
            "minerais" => self.minerais += v,
            "vitesse" => self.vitesse += v,
            "recherche" => self.recherche += v,
            "influence" => self.influence += v,
            "croissance" => self.croissance += v,
            "troupes" => self.troupes += v,
            "attaque" => self.attaque += v,
            "defense" => self.defense += v,
            "entretien" => self.entretien += v,
            "commerce" => self.commerce += v,
            "opinion" => self.opinion.push((source.to_string(), v)),
            _ => {}
        }
    }
    /// Facteur (jamais sous 20 %, meme sous une pluie de sanctions).
    pub fn f(v: f64) -> f64 {
        (1.0 + v).max(0.2)
    }
}

// ══════════════════════════════════════════════════════════════════
// Donnees sauvegardees (Pays::strat)
// ══════════════════════════════════════════════════════════════════
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Strategie {
    #[serde(default)]
    pub politiques: Vec<String>,
    /// Prochain changement possible, par domaine (unix s).
    #[serde(default)]
    pub delais: BTreeMap<String, i64>,
    #[serde(default)]
    pub decision: Option<Decision>,
    #[serde(default)]
    pub prochaine_decision: i64,
    /// Dernieres decisions proposees (pour ne pas les repeter).
    #[serde(default)]
    pub vues: Vec<String>,
    #[serde(default)]
    pub effets: Vec<EffetDurable>,
    /// Jour (unix / 86400) des missions en cours.
    #[serde(default)]
    pub jour: i64,
    #[serde(default)]
    pub missions: Vec<Mission>,
    #[serde(default)]
    pub mission_changee: bool,
    #[serde(default)]
    pub compteurs: BTreeMap<String, f64>,
    #[serde(default)]
    pub ambition: String,
    #[serde(default)]
    pub ambition_delai: i64,
    /// Paliers atteints par ambition (0 a 3).
    #[serde(default)]
    pub paliers: BTreeMap<String, u8>,
    /// Point de depart des ambitions : revenus/min et cases.
    #[serde(default)]
    pub repere: Option<[f64; 2]>,
    #[serde(default)]
    pub medailles: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Decision {
    pub id: String,
    pub limite: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct EffetDurable {
    pub source: String,
    pub genre: String,
    pub v: f64,
    pub fin: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Mission {
    pub genre: String,
    pub depart: f64,
    pub cible: f64,
    #[serde(default)]
    pub recue: bool,
}

// ══════════════════════════════════════════════════════════════════
// Politiques nationales
// ══════════════════════════════════════════════════════════════════
#[derive(Serialize)]
pub struct Politique {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub domaine: &'static str,
    pub desc: &'static str,
    pub effets: &'static [Ef],
}

const fn po(id: &'static str, nom: &'static str, icone: &'static str, domaine: &'static str, desc: &'static str, effets: &'static [Ef]) -> Politique {
    Politique { id, nom, icone, domaine, desc, effets }
}

/// Domaines : une seule politique active par domaine.
pub const DOMAINES: &[(&str, &str, &str)] = &[
    ("economie", "Économie", "coins"),
    ("societe", "Société", "people-group"),
    ("defense", "Défense", "shield-halved"),
    ("monde", "Relations avec le monde", "earth-europe"),
];

pub const POLITIQUES: &[Politique] = &[
    po("libre_echange", "Libre-échange", "scale-balanced", "economie", "Frontières ouvertes aux marchandises : l'idéal avec plusieurs accords commerciaux.", &[("commerce", 0.40), ("credits", 0.04), ("minerais", -0.08)]),
    po("protectionnisme", "Protectionnisme", "warehouse", "economie", "Produire chez soi : bien quand on est isolé ou sous embargo.", &[("minerais", 0.18), ("vitesse", 0.05), ("commerce", -0.40)]),
    po("grands_chantiers", "Grands chantiers", "helmet-safety", "economie", "L'État investit dans les infrastructures : tout se construit plus vite.", &[("vitesse", 0.25), ("credits", -0.08)]),
    po("austerite", "Austérité", "scissors", "economie", "Remplir les caisses, au prix du mécontentement.", &[("credits", 0.15), ("opinion", -8.0), ("croissance", -0.15)]),
    po("economie_guerre", "Économie de guerre", "industry", "economie", "Les usines tournent pour l'armée : elle coûte moins cher et grossit.", &[("entretien", -0.30), ("troupes", 0.10), ("vitesse", 0.08), ("credits", -0.06), ("opinion", -5.0)]),
    po("education", "Éducation d'abord", "graduation-cap", "societe", "Écoles et universités : la recherche s'envole.", &[("recherche", 0.18), ("credits", -0.06)]),
    po("familles", "Aide aux familles", "baby", "societe", "Une population qui grandit plus vite, à long terme.", &[("croissance", 0.35), ("opinion", 3.0), ("credits", -0.07)]),
    po("propagande", "Propagande", "bullhorn", "societe", "Le peuple applaudit, les savants et l'étranger un peu moins.", &[("opinion", 9.0), ("recherche", -0.08), ("influence", -0.12)]),
    po("etat_policier", "État policier", "handcuffs", "societe", "Moins de volontaires pour protester… et pour travailler avec le sourire.", &[("opinion", -4.0), ("defense", 0.06), ("vitesse", 0.10)]),
    po("mobilisation", "Mobilisation générale", "person-military-rifle", "defense", "Bien plus de soldats, moins de contribuables.", &[("troupes", 0.25), ("credits", -0.10), ("opinion", -4.0)]),
    po("defense_territoire", "Défense du territoire", "shield-halved", "defense", "Bunkers, réservistes, plans d'évacuation : tenir le pays.", &[("defense", 0.18), ("attaque", -0.10)]),
    po("doctrine_offensive", "Doctrine offensive", "burst", "defense", "Frapper vite et fort, quitte à dégarnir l'arrière.", &[("attaque", 0.15), ("defense", -0.08), ("entretien", 0.08)]),
    po("armee_reduite", "Armée réduite", "dove", "defense", "Peu de soldats, beaucoup d'économies : pour les nations paisibles.", &[("troupes", -0.25), ("entretien", -0.25), ("credits", 0.07), ("opinion", 3.0)]),
    po("rayonnement", "Rayonnement culturel", "masks-theater", "monde", "Films, sport, cuisine : le monde vous écoute.", &[("influence", 0.30), ("credits", -0.04)]),
    po("neutralite", "Neutralité", "scale-unbalanced", "monde", "Vous ne pouvez plus déclarer de guerre. En échange, la confiance de tous.", &[("opinion", 6.0), ("commerce", 0.25), ("defense", 0.08)]),
    po("nationalisme", "Nationalisme", "flag", "monde", "La nation avant tout : fierté et ardeur, mais peu d'amis.", &[("opinion", 5.0), ("attaque", 0.05), ("influence", -0.20), ("commerce", -0.15)]),
];

pub const COUT_POLITIQUE: f64 = 50.0;
/// Delai avant de changer a nouveau dans le meme domaine (s).
pub const DELAI_POLITIQUE: i64 = 12 * 3600;
/// Technologies a posseder pour le 2e, 3e et 4e emplacement.
pub const PALIERS_POLITIQUES: [usize; 3] = [5, 15, 30];

pub fn politique(id: &str) -> Option<&'static Politique> {
    POLITIQUES.iter().find(|x| x.id == id)
}

pub fn emplacements(p: &Pays) -> usize {
    1 + PALIERS_POLITIQUES.iter().filter(|&&n| p.techs.len() >= n).count()
}

pub fn a_politique(p: &Pays, id: &str) -> bool {
    p.strat.politiques.iter().any(|x| x == id)
}

// ══════════════════════════════════════════════════════════════════
// Decisions
// ══════════════════════════════════════════════════════════════════
/// Effets immediats : `credits`, `minerais`, `recherche` en minutes de
/// production ; `influence`, `opinion` en points ; `troupes`, `pop` en parts.
pub struct Choix {
    pub nom: &'static str,
    pub immediat: &'static [Ef],
    pub durable: &'static [Ef],
    pub heures: f64,
    /// Probabilite d'echec, effets immediats d'un echec, texte de l'echec.
    pub risque: Option<(f64, &'static [Ef], &'static str)>,
}

pub struct DecisionDef {
    pub id: &'static str,
    pub titre: &'static str,
    pub icone: &'static str,
    pub texte: &'static str,
    /// Condition d'apparition.
    pub si: fn(&Pays, &Bilan) -> bool,
    pub choix: &'static [Choix],
    /// Choix applique sans reponse (toujours gratuit).
    pub defaut: usize,
}

const fn ch(nom: &'static str, immediat: &'static [Ef], durable: &'static [Ef], heures: f64) -> Choix {
    Choix { nom, immediat, durable, heures, risque: None }
}

fn toujours(_: &Pays, _: &Bilan) -> bool { true }

pub const DECISIONS: &[DecisionDef] = &[
    DecisionDef { id: "transports", titre: "Grève des transports", icone: "train", si: toujours, defaut: 2,
        texte: "Trains et métros sont à l'arrêt. Les syndicats demandent une hausse de salaire, les patrons exigent la fermeté.",
        choix: &[
            ch("Négocier une hausse", &[("credits", -25.0), ("opinion", 4.0)], &[], 0.0),
            ch("Réquisitionner les conducteurs", &[("opinion", -5.0)], &[("vitesse", 0.10)], 8.0),
            ch("Laisser pourrir", &[], &[("credits", -0.06)], 8.0),
        ] },
    DecisionDef { id: "gisement", titre: "Un gisement découvert", icone: "gem", si: toujours, defaut: 1,
        texte: "Vos géologues ont trouvé un filon prometteur sous une réserve naturelle.",
        choix: &[
            ch("Creuser tout de suite", &[("minerais", 90.0), ("opinion", -4.0)], &[], 0.0),
            ch("Exploiter proprement", &[], &[("minerais", 0.12)], 36.0),
            ch("Vendre la concession", &[("credits", 50.0)], &[], 0.0),
        ] },
    DecisionDef { id: "seisme", titre: "Tremblement de terre", icone: "house-crack", si: toujours, defaut: 2,
        texte: "La terre a tremblé cette nuit. Des quartiers entiers sont sans toit.",
        choix: &[
            ch("Reconstruire sans compter", &[("credits", -50.0), ("opinion", 6.0)], &[], 0.0),
            ch("Envoyer l'armée", &[("opinion", 3.0)], &[("troupes", -0.10)], 12.0),
            ch("S'en remettre aux associations", &[("opinion", -4.0)], &[("vitesse", -0.08)], 12.0),
        ] },
    DecisionDef { id: "epidemie", titre: "Une épidémie se propage", icone: "virus", si: toujours, defaut: 0,
        texte: "Un virus inconnu remplit les hôpitaux. Les médecins réclament une réponse rapide.",
        choix: &[
            ch("Confiner le pays", &[("opinion", -2.0)], &[("credits", -0.08)], 18.0),
            ch("Vacciner toute la population", &[("credits", -60.0), ("opinion", 4.0)], &[], 0.0),
            ch("Ne rien changer", &[("pop", -0.004), ("opinion", -5.0)], &[], 0.0),
        ] },
    DecisionDef { id: "refugies", titre: "Des réfugiés à la frontière", icone: "people-roof", si: toujours, defaut: 1,
        texte: "Des familles fuient un conflit et demandent l'asile. Le monde regarde votre réponse.",
        choix: &[
            ch("Les accueillir tous", &[("pop", 0.006), ("influence", 12.0), ("opinion", -3.0)], &[], 0.0),
            ch("Accueil limité", &[("pop", 0.002), ("influence", 3.0)], &[], 0.0),
            ch("Fermer la frontière", &[("influence", -8.0), ("opinion", 2.0)], &[], 0.0),
        ] },
    DecisionDef { id: "scandale", titre: "Un ministre dans la tourmente", icone: "user-tie", si: toujours, defaut: 2,
        texte: "La presse accuse votre ministre des Finances d'avoir caché de l'argent à l'étranger.",
        choix: &[
            ch("Le limoger", &[("influence", -4.0), ("opinion", 4.0)], &[], 0.0),
            Choix { nom: "Étouffer l'affaire", immediat: &[("influence", 4.0)], durable: &[], heures: 0.0, risque: Some((0.5, &[("opinion", -10.0)], "Un journal publie toutes les preuves : l'affaire vous éclabousse.")) },
            ch("Le défendre", &[("opinion", -3.0)], &[], 0.0),
        ] },
    DecisionDef { id: "investisseur", titre: "Un investisseur étranger", icone: "sack-dollar", si: toujours, defaut: 2,
        texte: "Un milliardaire veut racheter votre premier groupe industriel, comptant.",
        choix: &[
            ch("Vendre", &[("credits", 70.0), ("influence", -8.0), ("opinion", -2.0)], &[], 0.0),
            Choix { nom: "Faire monter les enchères", immediat: &[("credits", 110.0)], durable: &[], heures: 0.0, risque: Some((0.55, &[], "L'investisseur se lasse et part investir ailleurs.")) },
            ch("Refuser", &[("opinion", 2.0)], &[], 0.0),
        ] },
    DecisionDef { id: "brevet", titre: "Une percée scientifique", icone: "lightbulb", si: toujours, defaut: 2,
        texte: "Une équipe de vos chercheurs vient de faire une découverte majeure. Qu'en faites-vous ?",
        choix: &[
            ch("La publier pour tous", &[("influence", 15.0)], &[], 0.0),
            ch("Déposer un brevet", &[("credits", 45.0)], &[], 0.0),
            ch("La garder secrète", &[], &[("recherche", 0.15)], 24.0),
        ] },
    DecisionDef { id: "tension", titre: "Tension à la frontière", icone: "tower-observation", si: toujours, defaut: 2,
        texte: "Des avions inconnus ont frôlé votre espace aérien. L'état-major veut montrer les muscles.",
        choix: &[
            ch("Grandes manœuvres", &[("credits", -20.0), ("influence", -3.0)], &[("defense", 0.12)], 24.0),
            ch("Ouvrir le dialogue", &[("influence", 7.0)], &[("defense", -0.04)], 12.0),
            ch("Ne pas réagir", &[("opinion", -2.0)], &[], 0.0),
        ] },
    DecisionDef { id: "jeux", titre: "Accueillir les Jeux mondiaux", icone: "medal", si: toujours, defaut: 1,
        texte: "Le comité cherche un pays hôte. C'est cher, mais toute la planète aura les yeux sur vous.",
        choix: &[
            ch("Présenter une candidature", &[("credits", -90.0), ("influence", 35.0), ("opinion", 6.0)], &[], 0.0),
            ch("Passer son tour", &[], &[], 0.0),
        ] },
    DecisionDef { id: "maree_noire", titre: "Marée noire", icone: "oil-well", si: |_, b| b.n("puits_petrole") > 0.0, defaut: 2,
        texte: "Un de vos puits fuit. Le pétrole atteint les plages.",
        choix: &[
            ch("Tout nettoyer", &[("credits", -40.0), ("opinion", 3.0)], &[], 0.0),
            Choix { nom: "Faire payer l'exploitant", immediat: &[("credits", 30.0), ("opinion", 3.0)], durable: &[], heures: 0.0, risque: Some((0.5, &[("credits", -15.0), ("opinion", -3.0)], "L'exploitant gagne son procès, vous payez les frais.")) },
            ch("Minimiser", &[("opinion", -5.0), ("influence", -4.0)], &[], 0.0),
        ] },
    DecisionDef { id: "cerveaux", titre: "Fuite des cerveaux", icone: "brain", si: |_, b| b.n("laboratoire") > 0.0, defaut: 2,
        texte: "Vos meilleurs ingénieurs reçoivent des offres de l'étranger.",
        choix: &[
            ch("Doubler leurs primes", &[("credits", -35.0)], &[("recherche", 0.10)], 24.0),
            ch("Leur interdire de partir", &[("opinion", -4.0), ("influence", -3.0)], &[], 0.0),
            ch("Les laisser partir", &[("influence", 2.0)], &[("recherche", -0.08)], 18.0),
        ] },
    DecisionDef { id: "trafic", titre: "Trafic d'armes", icone: "gun", si: |_, b| b.n("caserne") > 0.0, defaut: 1,
        texte: "La police a repéré un immense stock d'armes clandestines.",
        choix: &[
            ch("Les racheter pour l'armée", &[("credits", -30.0), ("troupes", 0.05)], &[], 0.0),
            ch("Démanteler le réseau", &[("opinion", 3.0), ("influence", 3.0)], &[], 0.0),
            ch("Prendre sa part", &[("credits", 40.0), ("opinion", -6.0)], &[], 0.0),
        ] },
    DecisionDef { id: "etudiants", titre: "Les étudiants dans la rue", icone: "graduation-cap", si: toujours, defaut: 2,
        texte: "Amphis surchargés, bourses en retard : les campus sont bloqués.",
        choix: &[
            ch("Financer les universités", &[("credits", -45.0), ("opinion", 3.0)], &[("recherche", 0.12)], 24.0),
            ch("Évacuer les campus", &[("opinion", -6.0), ("influence", -2.0)], &[("vitesse", 0.05)], 12.0),
            ch("Attendre les vacances", &[("opinion", -2.0)], &[], 0.0),
        ] },
    DecisionDef { id: "canicule", titre: "Canicule", icone: "temperature-high", si: |_, b| b.elec_cons > 0.0, defaut: 1,
        texte: "Il fait 45 degrés, les climatiseurs font sauter le réseau électrique.",
        choix: &[
            ch("Acheter du courant à l'étranger", &[("credits", -30.0), ("opinion", 2.0)], &[], 0.0),
            ch("Arrêter les chantiers l'après-midi", &[], &[("vitesse", -0.10)], 12.0),
            ch("Couper les quartiers à tour de rôle", &[("opinion", -5.0)], &[], 0.0),
        ] },
    DecisionDef { id: "cyberattaque", titre: "Cyberattaque", icone: "user-secret", si: |p, _| p.techs.len() >= 5, defaut: 2,
        texte: "Des pirates ont pénétré les serveurs de l'État.",
        choix: &[
            Choix { nom: "Contre-attaquer", immediat: &[("recherche", 60.0)], durable: &[], heures: 0.0, risque: Some((0.45, &[("credits", -35.0), ("influence", -5.0)], "La contre-attaque échoue et fait la une des journaux.")) },
            ch("Payer des experts", &[("credits", -25.0)], &[("recherche", 0.05)], 24.0),
            ch("Débrancher les serveurs", &[], &[("recherche", -0.10)], 12.0),
        ] },
    DecisionDef { id: "veterans", titre: "Les anciens combattants", icone: "medal", si: |p, _| p.deuil > 50.0, defaut: 1,
        texte: "Les familles des soldats tombés demandent la reconnaissance de la nation.",
        choix: &[
            ch("Pensions et monument", &[("credits", -40.0), ("opinion", 7.0)], &[], 0.0),
            ch("Un discours", &[("opinion", 2.0)], &[], 0.0),
            ch("Une grande parade", &[("credits", -20.0), ("opinion", 3.0)], &[("attaque", 0.06)], 24.0),
        ] },
    DecisionDef { id: "tourisme", titre: "Année touristique record", icone: "umbrella-beach", si: toujours, defaut: 2,
        texte: "Les visiteurs affluent du monde entier. Les hôtels affichent complet.",
        choix: &[
            ch("Campagne mondiale", &[("credits", -20.0), ("influence", 5.0)], &[("credits", 0.08)], 36.0),
            ch("Taxer les touristes", &[("credits", 35.0), ("influence", -4.0)], &[], 0.0),
            ch("En profiter tranquillement", &[], &[("credits", 0.03)], 24.0),
        ] },
    DecisionDef { id: "ia", titre: "L'intelligence artificielle au travail", icone: "robot", si: |p, _| p.techs.len() >= 12, defaut: 2,
        texte: "Les entreprises veulent remplacer des milliers de postes par des machines.",
        choix: &[
            ch("Foncer", &[("opinion", -6.0)], &[("credits", 0.10), ("vitesse", 0.10)], 36.0),
            ch("Taxer les machines", &[("credits", 30.0)], &[("vitesse", -0.05)], 24.0),
            ch("Protéger les emplois", &[("opinion", 3.0)], &[("recherche", -0.05)], 24.0),
        ] },
    DecisionDef { id: "mercenaires", titre: "Une compagnie de mercenaires", icone: "person-rifle", si: |p, _| p.techs.len() >= 5, defaut: 2,
        texte: "Des soldats de fortune offrent leurs services. Leur chef sent le cigare et les ennuis.",
        choix: &[
            Choix { nom: "Les engager", immediat: &[("credits", -40.0), ("troupes", 0.12)], durable: &[], heures: 0.0, risque: Some((0.3, &[("credits", -40.0)], "Ils encaissent l'avance et disparaissent dans la nature.")) },
            ch("Les faire arrêter", &[("influence", 6.0)], &[], 0.0),
            ch("Les renvoyer", &[], &[], 0.0),
        ] },
];

/// Delai de reponse a une decision.
pub const DELAI_DECISION: i64 = 12 * 3600;

pub fn decision(id: &str) -> Option<&'static DecisionDef> {
    DECISIONS.iter().find(|d| d.id == id)
}

/// Valeur reelle d'un effet immediat pour cette nation.
fn montant(p: &Pays, b: &Bilan, genre: &str, v: f64) -> f64 {
    let x = match genre {
        "credits" => v * b.prod[CR].max(60.0),
        "minerais" => v * b.prod[ME].max(15.0),
        "recherche" => v * b.recherche.max(12.0),
        "troupes" => v * b.troupes_max,
        "pop" => v * p.pop * 1000.0,
        _ => v,
    };
    x.round()
}

/// Applique des effets immediats. Les pertes ne descendent jamais sous zero.
fn appliquer(p: &mut Pays, b: &Bilan, effets: &[Ef], source: &str) {
    for &(g, v) in effets {
        let x = montant(p, b, g, v);
        match g {
            "credits" => p.res[CR] = (p.res[CR] + x).max(0.0),
            "minerais" => p.res[ME] = (p.res[ME] + x).max(0.0),
            "recherche" => p.recherche_stock = (p.recherche_stock + x).max(0.0),
            "influence" => p.influence = (p.influence + x).clamp(0.0, 1000.0f64.max(p.influence)),
            // L'opinion revient vite vers sa cible : l'effet compte 24 heures.
            "opinion" => {
                p.opinion = (p.opinion + x).clamp(0.0, 100.0);
                let fin = chrono::Utc::now().timestamp() + 86_400;
                p.strat.effets.push(EffetDurable { source: source.into(), genre: g.into(), v: x, fin });
            }
            "troupes" => p.troupes = (p.troupes + x).clamp(0.0, b.troupes_max.max(p.troupes)),
            "pop" => p.pop = (p.pop + x / 1000.0).max(1.0),
            _ => {}
        }
    }
}

fn nom_genre(g: &str) -> &'static str {
    match g {
        "credits" => "Crédits", "minerais" => "Minerais", "vitesse" => "Vitesse de construction", "recherche" => "Recherche",
        "influence" => "Influence", "croissance" => "Croissance de la population", "troupes" => "Troupes maximum", "attaque" => "Attaque",
        "defense" => "Défense", "entretien" => "Entretien de l'armée", "commerce" => "Commerce", "opinion" => "Opinion", "pop" => "Habitants",
        _ => "?",
    }
}

fn milliers(x: f64) -> String {
    let s = format!("{}", x.abs().round() as i64);
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

/// [texte, bon (true) ou mauvais (false)].
fn textes(p: &Pays, b: &Bilan, c: &[Ef]) -> Vec<Value> {
    c.iter()
        .map(|&(g, v)| {
            let x = montant(p, b, g, v);
            let quoi = match g { "credits" => "crédits", "minerais" => "minerais", "recherche" => "points de recherche", "influence" => "influence", "opinion" => "opinion", "troupes" => "soldats", "pop" => "habitants", _ => "" };
            json!([format!("{}{} {}", if x >= 0.0 { "+" } else { "−" }, milliers(x), quoi) + if g == "opinion" { " (24 h)" } else { "" }, x >= 0.0])
        })
        .collect()
}

fn textes_durables(c: &[Ef], heures: f64) -> Vec<Value> {
    c.iter()
        .map(|&(g, v)| {
            let bon = if g == "entretien" { v < 0.0 } else { v >= 0.0 };
            json!([format!("{} {}{} % pendant {} h", nom_genre(g), if v >= 0.0 { "+" } else { "−" }, (v.abs() * 100.0).round(), heures), bon])
        })
        .collect()
}

/// La decision en attente, prete a afficher (montants calcules).
pub fn vue_decision(p: &Pays, b: &Bilan) -> Value {
    let Some(d) = &p.strat.decision else { return Value::Null };
    let Some(def) = decision(&d.id) else { return Value::Null };
    json!({
        "id": def.id, "titre": def.titre, "icone": def.icone, "texte": def.texte, "limite": d.limite, "defaut": def.defaut,
        "choix": def.choix.iter().map(|c| {
            let mut t = textes(p, b, c.immediat);
            t.extend(textes_durables(c.durable, c.heures));
            let prix = c.immediat.iter().filter(|(g, v)| *g == "credits" && *v < 0.0).map(|(g, v)| -montant(p, b, g, *v)).sum::<f64>();
            json!({ "nom": c.nom, "effets": t, "prix": prix, "risque": c.risque.as_ref().map(|r| json!({ "p": (r.0 * 100.0).round(), "effets": textes(p, b, r.1) })) })
        }).collect::<Vec<_>>(),
    })
}

fn trancher(m: &mut Monde, pid: u32, b: &Bilan, k: usize, auto: bool, rng: &mut impl Rng) -> Result<String, String> {
    let maint = chrono::Utc::now().timestamp();
    let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
    let id = p.strat.decision.as_ref().ok_or("Aucune décision en attente.")?.id.clone();
    let def = decision(&id).ok_or("Décision inconnue.")?;
    let c = def.choix.get(k).ok_or("Choix inconnu.")?;
    let prix: f64 = c.immediat.iter().filter(|(g, v)| *g == "credits" && *v < 0.0).map(|(g, v)| -montant(p, b, g, *v)).sum();
    if prix > p.res[CR] {
        return Err(format!("Il vous faut {} crédits pour ce choix.", milliers(prix)));
    }
    p.strat.decision = None;
    p.strat.prochaine_decision = maint + rng.gen_range(5 * 3600..9 * 3600);
    let mut suite = String::new();
    match c.risque {
        Some((proba, echec, texte)) if rng.gen::<f64>() < proba => {
            appliquer(p, b, echec, def.titre);
            suite = format!(" {}", texte);
        }
        _ => {
            appliquer(p, b, c.immediat, def.titre);
            for &(g, v) in c.durable {
                p.strat.effets.push(EffetDurable { source: def.titre.into(), genre: g.into(), v, fin: maint + (c.heures * 3600.0) as i64 });
            }
            if c.risque.is_some() {
                suite = " Le pari est gagné.".into();
            }
        }
    }
    if !auto {
        compter(p, "decisions", 1.0);
    }
    let texte = format!("{} : « {} »{}.{}", def.titre, c.nom, if auto { " (sans réponse de votre part)" } else { "" }, suite);
    m.evenement(Some(pid), "info", texte.clone(), None);
    Ok(texte)
}

// ══════════════════════════════════════════════════════════════════
// Missions du jour
// ══════════════════════════════════════════════════════════════════
/// (id, icone, texte avec {n}, aide)
pub const MISSIONS: &[(&str, &str, &str, &str)] = &[
    ("batiments", "helmet-safety", "Terminer {n} chantiers", "Clic gauche sur une de vos cases, puis Construire ou Améliorer."),
    ("cases", "map-location-dot", "Gagner {n} provinces", "Clic droit sur une terre voisine, neutre ou ennemie."),
    ("techs", "flask", "Terminer {n} recherche(s)", "Menu Recherche : la file d'attente travaille même quand vous dormez."),
    ("recrues", "person-military-rifle", "Former {n} soldats", "Menu Population ou recrutement automatique."),
    ("unites", "truck-monster", "Produire {n} unités de matériel", "Usine de blindés, base aérienne, chantier naval ou silo."),
    ("commerce", "store", "Échanger pour {n} crédits au marché", "Menu Marché : achats et ventes comptent."),
    ("decisions", "scale-balanced", "Prendre {n} décision(s)", "Les décisions arrivent toutes les quelques heures."),
    ("aide", "hand-holding-heart", "Envoyer {n} crédits d'aide à une autre nation", "Clic sur un pays, Diplomatie, Envoyer une aide."),
];

/// Recompense d'une mission : minutes de production, et influence.
pub const PRIME_MISSION: &[Ef] = &[("credits", 40.0), ("recherche", 25.0), ("influence", 5.0)];
/// Les trois missions du jour accomplies.
pub const PRIME_JOUR: &[Ef] = &[("credits", 60.0), ("influence", 15.0)];

pub fn compter(p: &mut Pays, genre: &str, n: f64) {
    if n > 0.0 && n.is_finite() {
        *p.strat.compteurs.entry(genre.to_string()).or_insert(0.0) += n;
    }
}

fn arrondi(x: f64) -> f64 {
    let e = 10f64.powf((x.max(1.0)).log10().floor() - 1.0).max(1.0);
    (x / e).round() * e
}

fn cible_mission(p: &Pays, b: &Bilan, genre: &str) -> Option<f64> {
    Some(match genre {
        "batiments" => 3.0,
        "cases" => 30.0,
        "techs" => {
            if p.techs.len() + 1 >= TECHS.len() { return None; }
            1.0
        }
        "recrues" => arrondi((b.troupes_max * 0.08).max(100.0)),
        "unites" => {
            if ["usine_blindes", "aeroport", "port", "silo"].iter().all(|x| b.n(x) == 0.0) { return None; }
            3.0
        }
        "commerce" => arrondi(b.prod[CR].max(60.0) * 30.0),
        "decisions" => 1.0,
        "aide" => arrondi(b.prod[CR].max(60.0) * 15.0),
        _ => return None,
    })
}

fn tirer_mission(p: &Pays, b: &Bilan, exclus: &[String], rng: &mut impl Rng) -> Option<Mission> {
    let libres: Vec<(&str, f64)> = MISSIONS
        .iter()
        .filter(|x| !exclus.iter().any(|e| e == x.0))
        .filter_map(|x| cible_mission(p, b, x.0).map(|c| (x.0, c)))
        .collect();
    if libres.is_empty() {
        return None;
    }
    let (g, cible) = libres[rng.gen_range(0..libres.len())];
    Some(Mission { genre: g.into(), depart: p.strat.compteurs.get(g).copied().unwrap_or(0.0), cible, recue: false })
}

fn accomplie(p: &Pays, x: &Mission) -> bool {
    p.strat.compteurs.get(&x.genre).copied().unwrap_or(0.0) - x.depart >= x.cible - 1e-6
}

/// Remet la prime d'une mission (et celle du jour si c'etait la derniere).
fn primer(p: &mut Pays, b: &Bilan, k: usize) -> bool {
    appliquer(p, b, PRIME_MISSION, "Mission");
    p.strat.missions[k].recue = true;
    *p.strat.compteurs.entry("missions".into()).or_insert(0.0) += 1.0;
    let tout = p.strat.missions.iter().all(|x| x.recue);
    if tout {
        appliquer(p, b, PRIME_JOUR, "Mission");
    }
    tout
}

// ══════════════════════════════════════════════════════════════════
// Ambitions nationales
// ══════════════════════════════════════════════════════════════════
#[derive(Serialize)]
pub struct Ambition {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub desc: &'static str,
    /// Mesure affichee.
    pub mesure: &'static str,
    /// Seuils des 3 paliers (pour `relatif` : multiples du depart).
    pub seuils: [f64; 3],
    pub relatif: bool,
    /// Bonus par palier.
    pub bonus: &'static [Ef],
}

pub const AMBITIONS: &[Ambition] = &[
    Ambition { id: "economie", nom: "Géant économique", icone: "coins", desc: "Bâtir l'économie que le monde vous envie.", mesure: "crédits produits par minute", seuils: [2.0, 5.0, 12.0], relatif: true, bonus: &[("credits", 0.04), ("commerce", 0.08)] },
    Ambition { id: "empire", nom: "Empire", icone: "map", desc: "Repousser les frontières, toujours plus loin.", mesure: "provinces", seuils: [1.15, 1.5, 2.5], relatif: true, bonus: &[("troupes", 0.05), ("attaque", 0.03)] },
    Ambition { id: "science", nom: "Phare scientifique", icone: "flask", desc: "Comprendre avant les autres.", mesure: "technologies", seuils: [12.0, 24.0, 40.0], relatif: false, bonus: &[("recherche", 0.06)] },
    Ambition { id: "armee", nom: "Puissance militaire", icone: "shield-halved", desc: "Une armée que personne n'ose défier.", mesure: "puissance militaire", seuils: [150.0, 800.0, 3000.0], relatif: false, bonus: &[("defense", 0.04), ("entretien", -0.05)] },
    Ambition { id: "diplomatie", nom: "Grande diplomatie", icone: "handshake", desc: "Être au centre de toutes les tables.", mesure: "accords et votes", seuils: [3.0, 10.0, 25.0], relatif: false, bonus: &[("influence", 0.08), ("commerce", 0.08)] },
    Ambition { id: "bien_etre", nom: "Le pays où il fait bon vivre", icone: "heart", desc: "Garder l'opinion au-dessus de 65, jour après jour.", mesure: "heures avec une opinion d'au moins 65", seuils: [24.0, 96.0, 240.0], relatif: false, bonus: &[("opinion", 2.0), ("croissance", 0.08)] },
];

pub const DELAI_AMBITION: i64 = 3 * 86_400;

pub fn ambition(id: &str) -> Option<&'static Ambition> {
    AMBITIONS.iter().find(|a| a.id == id)
}

/// (valeur, seuils reels) d'une ambition.
fn mesure(p: &Pays, b: &Bilan, a: &Ambition) -> (f64, [f64; 3]) {
    let r = p.strat.repere.unwrap_or([b.prod[CR].max(1.0), b.cases as f64]);
    let c = |k: &str| p.strat.compteurs.get(k).copied().unwrap_or(0.0);
    match a.id {
        "economie" => (b.prod[CR], a.seuils.map(|s| (s * r[0]).round())),
        "empire" => (b.cases as f64, a.seuils.map(|s| (s * r[1]).round())),
        "science" => (p.techs.len() as f64, a.seuils),
        "armee" => (b.puissance, a.seuils),
        "diplomatie" => (c("accords") + c("votes"), a.seuils),
        _ => (c("bien_etre"), a.seuils),
    }
}

// ══════════════════════════════════════════════════════════════════
// Medailles
// ══════════════════════════════════════════════════════════════════
pub struct Medaille {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub desc: &'static str,
    pub si: fn(&Pays, &Bilan) -> bool,
}

/// Medailles d'un pays, pour sa fiche publique.
pub fn medailles_de(p: &Pays) -> Vec<Value> {
    MEDAILLES.iter().filter(|d| p.strat.medailles.iter().any(|x| x == d.id)).map(|d| json!({ "nom": d.nom, "icone": d.icone, "desc": d.desc })).collect()
}

fn cp(p: &Pays, k: &str) -> f64 {
    p.strat.compteurs.get(k).copied().unwrap_or(0.0)
}

pub const MEDAILLES: &[Medaille] = &[
    Medaille { id: "batisseur", nom: "Bâtisseur", icone: "helmet-safety", desc: "25 chantiers terminés", si: |p, _| cp(p, "batiments") >= 25.0 },
    Medaille { id: "architecte", nom: "Grand architecte", icone: "city", desc: "150 chantiers terminés", si: |p, _| cp(p, "batiments") >= 150.0 },
    Medaille { id: "curieux", nom: "Esprit curieux", icone: "flask", desc: "10 technologies", si: |p, _| p.techs.len() >= 10 },
    Medaille { id: "savant", nom: "Nation savante", icone: "atom", desc: "30 technologies", si: |p, _| p.techs.len() >= 30 },
    Medaille { id: "explorateur", nom: "Explorateur", icone: "compass", desc: "300 provinces gagnées", si: |p, _| cp(p, "cases") >= 300.0 },
    Medaille { id: "conquerant", nom: "Conquérant", icone: "flag", desc: "500 provinces prises à des nations", si: |p, _| p.stats.cases_conquises >= 500 },
    Medaille { id: "riche", nom: "Premier million", icone: "sack-dollar", desc: "1 million de crédits en caisse", si: |p, _| p.res[CR] >= 1.0e6 },
    Medaille { id: "marchand", nom: "Grand marchand", icone: "store", desc: "500 000 crédits échangés au marché", si: |p, _| cp(p, "commerce") >= 5.0e5 },
    Medaille { id: "partenaire", nom: "Partenaire fiable", icone: "handshake", desc: "3 accords commerciaux signés", si: |p, _| cp(p, "accords") >= 3.0 },
    Medaille { id: "genereux", nom: "Main tendue", icone: "hand-holding-heart", desc: "50 000 crédits d'aide envoyés", si: |p, _| cp(p, "aide") >= 5.0e4 },
    Medaille { id: "legislateur", nom: "Voix du monde", icone: "landmark", desc: "10 votes au Conseil mondial", si: |p, _| cp(p, "votes") >= 10.0 },
    Medaille { id: "decideur", nom: "Décideur", icone: "scale-balanced", desc: "20 décisions prises", si: |p, _| cp(p, "decisions") >= 20.0 },
    Medaille { id: "aime", nom: "Aimé du peuple", icone: "heart", desc: "Opinion à 85", si: |p, _| p.opinion >= 85.0 },
    Medaille { id: "general", nom: "Général", icone: "star", desc: "Armée d'élite (5 000 soldats, niveau 4)", si: |p, _| p.troupes >= 5000.0 && p.experience >= 4.0 },
    Medaille { id: "amiral", nom: "Amiral", icone: "ship", desc: "10 navires de guerre", si: |p, _| p.materiel.iter().filter(|(t, _)| unite(t).map(|u| u.domaine == DOM_MER).unwrap_or(false)).map(|(_, n)| *n).sum::<u32>() >= 10 },
    Medaille { id: "as", nom: "Maître du ciel", icone: "jet-fighter", desc: "25 avions", si: |p, _| p.materiel.iter().filter(|(t, _)| unite(t).map(|u| u.domaine == DOM_AIR).unwrap_or(false)).map(|(_, n)| *n).sum::<u32>() >= 25 },
    Medaille { id: "merveille", nom: "Merveille du monde", icone: "monument", desc: "Un grand projet mondial achevé", si: |p, _| cp(p, "projets") >= 1.0 },
    Medaille { id: "assidu", nom: "Assidu", icone: "calendar-check", desc: "30 missions du jour accomplies", si: |p, _| cp(p, "missions") >= 30.0 },
];

/// Influence offerte par medaille.
pub const PRIME_MEDAILLE: f64 = 10.0;

// ══════════════════════════════════════════════════════════════════
// Bonus en cours
// ══════════════════════════════════════════════════════════════════
pub fn mods(m: &Monde, p: &Pays) -> Mods {
    let mut o = Mods::default();
    for id in &p.strat.politiques {
        if let Some(d) = politique(id) {
            for &(g, v) in d.effets {
                o.ajoute(g, v, d.nom);
            }
        }
    }
    let maint = chrono::Utc::now().timestamp();
    for e in &p.strat.effets {
        if e.fin > maint {
            o.ajoute(&e.genre, e.v, &e.source);
        }
    }
    if let Some(a) = ambition(&p.strat.ambition) {
        let n = p.strat.paliers.get(a.id).copied().unwrap_or(0) as f64;
        if n > 0.0 {
            for &(g, v) in a.bonus {
                o.ajoute(g, v * n, a.nom);
            }
        }
    }
    crate::diplomatie::mods(m, p, &mut o, maint);
    o
}

// ══════════════════════════════════════════════════════════════════
// Au fil du temps
// ══════════════════════════════════════════════════════════════════
pub fn evoluer(m: &mut Monde, bl: &HashMap<u32, Bilan>, dt: f64) {
    const PAS: f64 = 5.0;
    if (m.temps / PAS).floor() == ((m.temps - dt) / PAS).floor() {
        return;
    }
    let maint = chrono::Utc::now().timestamp();
    let mut rng = rand::thread_rng();
    let ids: Vec<u32> = m.pays.values().filter(|p| !p.elimine).map(|p| p.id).collect();
    for pid in ids {
        let Some(b) = bl.get(&pid) else { continue };
        if b.cases == 0 {
            continue;
        }
        let mut evts: Vec<(&str, String)> = Vec::new();
        let mut echue = false;
        {
            let p = m.pays.get_mut(&pid).unwrap();
            if p.strat.repere.is_none() {
                p.strat.repere = Some([b.prod[CR].max(1.0), b.cases as f64]);
            }
            p.strat.effets.retain(|e| e.fin > maint);
            if p.opinion >= 65.0 {
                compter(p, "bien_etre", PAS / 3600.0);
            }
            // Decisions
            match &p.strat.decision {
                Some(d) => echue = d.limite <= maint || decision(&d.id).is_none(),
                // Un debutant n'a pas encore vu ce menu (etapes.rs).
                None if p.etape < crate::etapes::GOUVERNER => {}
                None => {
                    if p.strat.prochaine_decision == 0 {
                        // La premiere arrive vite, pour decouvrir le systeme.
                        p.strat.prochaine_decision = maint + 10 * 60;
                    } else if p.strat.prochaine_decision <= maint {
                        let libres: Vec<&DecisionDef> = DECISIONS.iter().filter(|d| !p.strat.vues.iter().any(|v| v == d.id) && (d.si)(p, b)).collect();
                        if libres.is_empty() {
                            p.strat.vues.clear();
                        } else {
                            let d = libres[rng.gen_range(0..libres.len())];
                            p.strat.decision = Some(Decision { id: d.id.into(), limite: maint + DELAI_DECISION });
                            p.strat.vues.push(d.id.into());
                            if p.strat.vues.len() > 12 {
                                p.strat.vues.remove(0);
                            }
                            evts.push(("info", format!("Décision à prendre : {}.", d.titre.to_lowercase())));
                        }
                    }
                }
            }
            // Missions du jour (les primes oubliees de la veille sont versees).
            let jour = maint.div_euclid(86_400);
            if p.strat.jour != jour || p.strat.missions.is_empty() {
                for k in 0..p.strat.missions.len() {
                    let x = p.strat.missions[k].clone();
                    if !x.recue && accomplie(p, &x) {
                        primer(p, b, k);
                    }
                }
                p.strat.jour = jour;
                p.strat.mission_changee = false;
                p.strat.missions.clear();
                for _ in 0..3 {
                    let deja: Vec<String> = p.strat.missions.iter().map(|x| x.genre.clone()).collect();
                    if let Some(x) = tirer_mission(p, b, &deja, &mut rng) {
                        p.strat.missions.push(x);
                    }
                }
            }
            // Ambition
            if let Some(a) = ambition(&p.strat.ambition) {
                let (v, s) = mesure(p, b, a);
                let n = s.iter().filter(|&&x| v + 1e-9 >= x).count() as u8;
                let avant = p.strat.paliers.get(a.id).copied().unwrap_or(0);
                if n > avant {
                    p.strat.paliers.insert(a.id.into(), n);
                    p.influence = (p.influence + 25.0 * (n - avant) as f64).min(1000.0f64.max(p.influence));
                    evts.push(("victoire", format!("Ambition « {} » : palier {} atteint, bonus permanent renforcé.", a.nom, n)));
                }
            }
            // Medailles
            for d in MEDAILLES {
                if !p.strat.medailles.iter().any(|x| x == d.id) && (d.si)(p, b) {
                    p.strat.medailles.push(d.id.into());
                    p.influence = (p.influence + PRIME_MEDAILLE).min(1000.0f64.max(p.influence));
                    evts.push(("victoire", format!("Médaille obtenue : {} ({}).", d.nom, d.desc)));
                }
            }
        }
        if echue {
            let k = m.pays[&pid].strat.decision.as_ref().and_then(|d| decision(&d.id)).map(|d| d.defaut);
            match k {
                Some(k) => {
                    let _ = trancher(m, pid, b, k, true, &mut rng);
                }
                None => m.pays.get_mut(&pid).unwrap().strat.decision = None,
            }
        }
        for (g, t) in evts {
            m.evenement(Some(pid), g, t, None);
        }
    }
}

// ══════════════════════════════════════════════════════════════════
// Ordres du joueur
// ══════════════════════════════════════════════════════════════════
pub fn commande(m: &mut Monde, pid: u32, b: &Bilan, cmd: &Value) -> Result<String, String> {
    let maint = chrono::Utc::now().timestamp();
    let id = cmd.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let k = cmd.get("k").and_then(|v| v.as_u64()).unwrap_or(99) as usize;
    match cmd.get("action").and_then(|v| v.as_str()).unwrap_or("") {
        "politique" => {
            let d = politique(&id).ok_or("Politique inconnue.")?;
            let en_guerre = m.pays.keys().any(|&o| m.en_guerre(pid, o));
            let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
            let delai = p.strat.delais.get(d.domaine).copied().unwrap_or(0) - maint;
            if a_politique(p, &id) {
                // On peut toujours abandonner une politique, mais le domaine reste fige.
                p.strat.politiques.retain(|x| *x != id);
                return Ok(format!("{} : politique abandonnée.", d.nom));
            }
            if delai > 0 {
                return Err(format!("Vous venez de changer de cap dans ce domaine : encore {} h {:02}.", delai / 3600, delai / 60 % 60));
            }
            if id == "neutralite" && en_guerre {
                return Err("Impossible d'être neutre en pleine guerre : signez d'abord la paix.".into());
            }
            let remplace = p.strat.politiques.iter().any(|x| politique(x).map(|y| y.domaine == d.domaine).unwrap_or(false));
            let max = emplacements(p);
            if !remplace && p.strat.politiques.len() >= max {
                return Err(match PALIERS_POLITIQUES.get(max - 1) {
                    Some(n) => format!("Tous vos emplacements sont pris : le prochain s'ouvre à {} technologies.", n),
                    None => "Tous vos emplacements sont pris.".into(),
                });
            }
            if p.influence < COUT_POLITIQUE {
                return Err(format!("Adopter une politique coûte {} d'influence.", COUT_POLITIQUE));
            }
            p.influence -= COUT_POLITIQUE;
            p.strat.politiques.retain(|x| politique(x).map(|y| y.domaine != d.domaine).unwrap_or(false));
            p.strat.politiques.push(id);
            p.strat.delais.insert(d.domaine.into(), maint + DELAI_POLITIQUE);
            Ok(format!("Nouvelle politique : {}.", d.nom))
        }
        "decider" => {
            // La decision affichee chez le joueur doit etre encore la bonne.
            if m.pays.get(&pid).and_then(|p| p.strat.decision.as_ref()).map(|d| d.id != id).unwrap_or(true) {
                return Err("Cette décision n'est plus d'actualité.".into());
            }
            trancher(m, pid, b, k, false, &mut rand::thread_rng())
        }
        "mission_prime" => {
            let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
            let x = p.strat.missions.get(k).cloned().ok_or("Mission introuvable.")?;
            if x.recue {
                return Err("Prime déjà reçue.".into());
            }
            if !accomplie(p, &x) {
                return Err("Mission pas encore accomplie.".into());
            }
            Ok(if primer(p, b, k) { "Les trois missions du jour sont accomplies : prime du jour versée en plus !".into() } else { "Prime de mission reçue.".into() })
        }
        "mission_changer" => {
            let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
            if p.strat.mission_changee {
                return Err("Une seule mission peut être changée par jour.".into());
            }
            let x = p.strat.missions.get(k).cloned().ok_or("Mission introuvable.")?;
            if x.recue || accomplie(p, &x) {
                return Err("Cette mission est déjà accomplie.".into());
            }
            let deja: Vec<String> = p.strat.missions.iter().map(|x| x.genre.clone()).collect();
            let n = tirer_mission(p, b, &deja, &mut rand::thread_rng()).ok_or("Aucune autre mission possible pour l'instant.")?;
            p.strat.missions[k] = n;
            p.strat.mission_changee = true;
            Ok("Mission remplacée.".into())
        }
        "ambition" => {
            let a = ambition(&id).ok_or("Ambition inconnue.")?;
            let p = m.pays.get_mut(&pid).ok_or("Pays introuvable.")?;
            if p.strat.ambition == id {
                return Err("C'est déjà votre ambition.".into());
            }
            let reste = p.strat.ambition_delai - maint;
            if reste > 0 {
                return Err(format!("On ne change pas d'ambition tous les jours : encore {} h.", reste / 3600 + 1));
            }
            p.strat.ambition = id;
            p.strat.ambition_delai = maint + DELAI_AMBITION;
            Ok(format!("Nouvelle ambition nationale : {}.", a.nom))
        }
        _ => Err("Ordre inconnu.".into()),
    }
}

/// Donnees fixes envoyees au client.
pub fn defs() -> Value {
    json!({
        "domaines": DOMAINES,
        "politiques": POLITIQUES,
        "cout_politique": COUT_POLITIQUE,
        "delai_politique": DELAI_POLITIQUE,
        "paliers_politiques": PALIERS_POLITIQUES,
        "missions": MISSIONS,
        "ambitions": AMBITIONS,
        "medailles": MEDAILLES.iter().map(|d| json!({ "id": d.id, "nom": d.nom, "icone": d.icone, "desc": d.desc })).collect::<Vec<_>>(),
    })
}

/// Ce qui depend de la nation : decision, primes, ambitions chiffrees.
pub fn vue(p: &Pays, b: &Bilan) -> Value {
    json!({
        "emplacements": emplacements(p),
        "decision": vue_decision(p, b),
        "prime": textes(p, b, PRIME_MISSION),
        "prime_jour": textes(p, b, PRIME_JOUR),
        "ambitions": AMBITIONS.iter().map(|a| { let (v, s) = mesure(p, b, a); json!({ "id": a.id, "v": v, "seuils": s }) }).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, joueur, BASE_ID};
    use crate::jeu::{self, Regles};

    const REGLES: Regles = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };

    fn monde() -> (Monde, u32) {
        let mut m = Monde::generer(60, 40, 7);
        fonder(&mut m, 1, &REGLES);
        let pid = *m.pays.keys().next().unwrap();
        for _ in 0..6 {
            jeu::tick(&mut m, 1.0);
        }
        (m, pid)
    }

    #[test]
    fn catalogue_strategie() {
        for p in POLITIQUES {
            assert!(DOMAINES.iter().any(|d| d.0 == p.domaine), "{}", p.id);
            let malus = p.effets.iter().any(|&(g, v)| (v < 0.0) != (g == "entretien"));
            assert!(malus || p.id == "neutralite", "{} n'a aucun inconvenient", p.id);
        }
        for d in DECISIONS {
            assert!(d.choix.len() >= 2 && d.defaut < d.choix.len(), "{}", d.id);
            // Un joueur absent ne perd jamais de credits d'un coup.
            assert!(d.choix[d.defaut].immediat.iter().all(|&(g, v)| g != "credits" || v >= 0.0), "{}", d.id);
        }
    }

    #[test]
    fn politiques_limitees_et_effectives() {
        let (mut m, pid) = monde();
        let j = joueur(BASE_ID);
        m.pays.get_mut(&pid).unwrap().influence = 500.0;
        let avant = jeu::bilans(&m)[&pid].recherche;
        jeu::commande(&mut m, &j, &json!({"action": "politique", "id": "education"}), &REGLES).unwrap();
        let apres = jeu::bilans(&m)[&pid].recherche;
        assert!((apres / avant - 1.18).abs() < 1e-6, "{} -> {}", avant, apres);
        assert!(jeu::commande(&mut m, &j, &json!({"action": "politique", "id": "austerite"}), &REGLES).is_err(), "un seul emplacement au depart");
        assert!(jeu::commande(&mut m, &j, &json!({"action": "politique", "id": "familles"}), &REGLES).is_err(), "delai du domaine");
        m.pays.get_mut(&pid).unwrap().techs = TECHS.iter().take(6).map(|t| t.id.to_string()).collect();
        jeu::commande(&mut m, &j, &json!({"action": "politique", "id": "austerite"}), &REGLES).unwrap();
        assert_eq!(m.pays[&pid].strat.politiques.len(), 2);
    }

    #[test]
    fn decision_choisie_ou_par_defaut() {
        let (mut m, pid) = monde();
        let j = joueur(BASE_ID);
        let maint = chrono::Utc::now().timestamp();
        m.pays.get_mut(&pid).unwrap().res[CR] = 1.0e6;
        m.pays.get_mut(&pid).unwrap().strat.decision = Some(Decision { id: "seisme".into(), limite: maint + 100 });
        let op = m.pays[&pid].opinion;
        jeu::commande(&mut m, &j, &json!({"action": "decider", "id": "seisme", "k": 0}), &REGLES).unwrap();
        assert!(m.pays[&pid].opinion > op + 5.0 && m.pays[&pid].res[CR] < 1.0e6);
        assert!(m.pays[&pid].strat.decision.is_none());
        // Sans reponse : choix par defaut, effet durable, sans cout.
        m.pays.get_mut(&pid).unwrap().strat.decision = Some(Decision { id: "seisme".into(), limite: maint - 1 });
        for _ in 0..6 {
            jeu::tick(&mut m, 1.0);
        }
        let p = &m.pays[&pid];
        assert!(p.strat.decision.is_none());
        assert!(p.strat.effets.iter().any(|e| e.genre == "vitesse" && e.v < 0.0));
    }

    #[test]
    fn missions_du_jour() {
        let (mut m, pid) = monde();
        let j = joueur(BASE_ID);
        assert_eq!(m.pays[&pid].strat.missions.len(), 3);
        assert!(jeu::commande(&mut m, &j, &json!({"action": "mission_prime", "k": 0}), &REGLES).is_err());
        let p = m.pays.get_mut(&pid).unwrap();
        for x in p.strat.missions.clone() {
            compter(p, &x.genre, x.cible);
        }
        let inf = p.influence;
        for k in 0..3 {
            jeu::commande(&mut m, &j, &json!({"action": "mission_prime", "k": k}), &REGLES).unwrap();
        }
        assert!((m.pays[&pid].influence - inf - 30.0).abs() < 1.0, "3 x 5 + 15");
        assert!(jeu::commande(&mut m, &j, &json!({"action": "mission_prime", "k": 0}), &REGLES).is_err(), "une seule fois");
    }

    #[test]
    fn ambition_et_paliers() {
        let (mut m, pid) = monde();
        let j = joueur(BASE_ID);
        jeu::commande(&mut m, &j, &json!({"action": "ambition", "id": "science"}), &REGLES).unwrap();
        m.pays.get_mut(&pid).unwrap().techs = TECHS.iter().take(13).map(|t| t.id.to_string()).collect();
        for _ in 0..6 {
            jeu::tick(&mut m, 1.0);
        }
        assert_eq!(m.pays[&pid].strat.paliers.get("science"), Some(&1));
        assert!((mods(&m, &m.pays[&pid]).recherche - 0.06).abs() < 1e-9);
        assert!(m.pays[&pid].strat.medailles.iter().any(|x| x == "curieux"));
    }
}
