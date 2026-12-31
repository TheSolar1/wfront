// ══════════════════════════════════════════════════════════════════
// defs.rs — Contenu du jeu (donnees statiques)
// Ressources, terrains, gisements, batiments, unites, technologies,
// specialisations nationales. Tout le reste du serveur lit ces tables ;
// le client les recoit telles quelles a la connexion (message "init").
// ══════════════════════════════════════════════════════════════════

use serde::Serialize;

// ── Ressources ────────────────────────────────────────────────────
// Les 4 minerais SONT les ressources de base (plus de petrole) : ce que
// coutent les batiments et les unites, ce que la raffinerie transforme en
// elements du tableau periodique.
pub const NB_RES: usize = 6;
pub const CR: usize = 0; // Credits
pub const NO: usize = 1; // Nourriture (retiree du jeu : toujours 0)
pub const ME: usize = 2; // Minerai commun
pub const LE: usize = 3; // Minerai legendaire
pub const UR: usize = 4; // Minerai radioactif
pub const TR: usize = 5; // Minerai rare

pub type Res = [f64; NB_RES];

#[derive(Serialize)]
pub struct ResDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub couleur: &'static str,
    /// Nom court (barre de ressources).
    pub court: &'static str,
    /// Ce que la ressource contient vraiment, et a quoi elle sert.
    pub contenu: &'static str,
    pub usage: &'static str,
    /// Prix de reference sur le marche mondial (en credits). 0 = non echangeable.
    pub prix_base: f64,
}

pub const RESSOURCES: [ResDef; NB_RES] = [
    ResDef { id: "credits", nom: "Crédits", icone: "res-credits", couleur: "#f59e0b", court: "Crédits",
        contenu: "La monnaie de la nation : impôts des habitants, territoire, pétrole vendu, ventes au marché.",
        usage: "Construire, recruter, entretenir l'armée, acheter au marché.", prix_base: 0.0 },
    ResDef { id: "nourriture", nom: "Nourriture", icone: "wheat-awn", couleur: "#84cc16", court: "Nourriture", contenu: "", usage: "", prix_base: 0.0 },
    ResDef { id: "minerai_commun", nom: "Minerais", icone: "res-minerais", couleur: "#94a3b8", court: "Minerais",
        contenu: "Fer, cuivre, bauxite (aluminium), charbon, silicium.",
        usage: "Presque tous les bâtiments et unités, le charbon des centrales thermiques, la raffinerie.", prix_base: 4.0 },
    // Introuvable au marche : seulement dans les crateres de meteorite.
    ResDef { id: "minerai_legendaire", nom: "Fragments de météorite", icone: "res-meteorite", couleur: "#f43f5e", court: "Météorite",
        contenu: "Iridium et matières venues de l'espace, d'où l'on tire les éléments superlourds.",
        usage: "Les produits les plus avancés (fabrication). Introuvable au marché : seulement dans les cratères.", prix_base: 0.0 },
    ResDef { id: "minerai_radioactif", nom: "Uranium", icone: "res-uranium", couleur: "#22c55e", court: "Uranium",
        contenu: "Minerai d'uranium et de thorium.",
        usage: "Enrichi au centre d'enrichissement : centrales nucléaires et bombes.", prix_base: 28.0 },
    ResDef { id: "minerai_rare", nom: "Minéraux rares", icone: "res-mineraux-rares", couleur: "#a855f7", court: "Minéraux rares",
        contenu: "Terres rares, lithium, cobalt, or, argent, platine.",
        usage: "Électronique, batteries, armes et bâtiments de haute technologie.", prix_base: 32.0 },
];

// ── Terrains ──────────────────────────────────────────────────────
pub const T_OCEAN: u8 = 0;
pub const T_MER: u8 = 1;
pub const T_PLAINE: u8 = 2;
pub const T_FORET: u8 = 3;
pub const T_COLLINE: u8 = 4;
pub const T_MONTAGNE: u8 = 5;
pub const T_DESERT: u8 = 6;
pub const T_TOUNDRA: u8 = 7;
/// Neant : la carte avalee par un trou noir. Infranchissable, meme en bateau.
pub const T_NEANT: u8 = 8;

#[derive(Serialize)]
pub struct TerrainDef {
    pub id: u8,
    pub nom: &'static str,
    pub couleur: &'static str,
    pub terre: bool,
    /// Multiplicateur du temps de traversee.
    pub cout_mvt: f64,
    /// Bonus de defense des troupes stationnees (0.25 = +25 %).
    pub defense: f64,
    /// Hauteur relative pour le rendu 3D.
    pub hauteur: f64,
}

pub const TERRAINS: [TerrainDef; 9] = [
    TerrainDef { id: T_OCEAN, nom: "Océan", couleur: "#1e4f7a", terre: false, cout_mvt: 1.0, defense: 0.0, hauteur: 0.05 },
    TerrainDef { id: T_MER, nom: "Mer côtière", couleur: "#2f7bb0", terre: false, cout_mvt: 1.0, defense: 0.0, hauteur: 0.1 },
    TerrainDef { id: T_PLAINE, nom: "Plaine", couleur: "#8fbf5a", terre: true, cout_mvt: 1.0, defense: 0.0, hauteur: 0.35 },
    TerrainDef { id: T_FORET, nom: "Forêt", couleur: "#3f7d3a", terre: true, cout_mvt: 1.5, defense: 0.25, hauteur: 0.45 },
    TerrainDef { id: T_COLLINE, nom: "Collines", couleur: "#a8a15c", terre: true, cout_mvt: 1.6, defense: 0.35, hauteur: 0.65 },
    TerrainDef { id: T_MONTAGNE, nom: "Montagnes", couleur: "#8a8176", terre: true, cout_mvt: 2.5, defense: 0.7, hauteur: 1.1 },
    TerrainDef { id: T_DESERT, nom: "Désert", couleur: "#d9c27e", terre: true, cout_mvt: 1.3, defense: 0.0, hauteur: 0.38 },
    TerrainDef { id: T_TOUNDRA, nom: "Toundra", couleur: "#b9c6c9", terre: true, cout_mvt: 1.4, defense: 0.1, hauteur: 0.42 },
    TerrainDef { id: T_NEANT, nom: "Néant", couleur: "#07030c", terre: false, cout_mvt: 1.0, defense: 0.0, hauteur: -2.0 },
];

pub fn est_terre(t: u8) -> bool {
    TERRAINS.get(t as usize).map(|d| d.terre).unwrap_or(false)
}

// ── Gisements ─────────────────────────────────────────────────────
pub const D_AUCUN: u8 = 0;
pub const D_PETROLE: u8 = 1;
pub const D_METAL: u8 = 2;
pub const D_URANIUM: u8 = 3;
pub const D_TERRES_RARES: u8 = 4;
pub const D_FERTILE: u8 = 5;
pub const D_METEORITE: u8 = 6;

#[derive(Serialize)]
pub struct DepotDef {
    pub id: u8,
    pub nom: &'static str,
    pub icone: &'static str,
    pub couleur: &'static str,
}

pub const DEPOTS: [DepotDef; 7] = [
    DepotDef { id: D_AUCUN, nom: "Aucun", icone: "", couleur: "" },
    DepotDef { id: D_PETROLE, nom: "Gisement de pétrole", icone: "oil-well", couleur: "#334155" },
    DepotDef { id: D_METAL, nom: "Filon de minerais", icone: "mountain", couleur: "#94a3b8" },
    DepotDef { id: D_URANIUM, nom: "Gisement d'uranium", icone: "radiation", couleur: "#22c55e" },
    DepotDef { id: D_TERRES_RARES, nom: "Gisement de minéraux rares", icone: "gem", couleur: "#a855f7" },
    // Ancien sol fertile (plus de nourriture) : jamais genere, garde pour les numeros.
    DepotDef { id: D_FERTILE, nom: "Sol fertile", icone: "seedling", couleur: "#65a30d" },
    DepotDef { id: D_METEORITE, nom: "Cratère de météorite", icone: "meteor", couleur: "#f43f5e" },
];

// ── Batiments ─────────────────────────────────────────────────────
#[derive(Serialize)]
pub struct BatDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub categorie: &'static str,
    pub desc: &'static str,
    /// Cout du niveau 1 ; niveau n = cout * 1.7^(n-1).
    pub cout: Res,
    /// Temps du niveau 1 en secondes ; niveau n = temps * 1.45^(n-1).
    pub temps: f64,
    pub tech: &'static str,
    pub depot: u8,
    pub cote: bool,
    /// Electricite par niveau : positif = produit, negatif = consomme.
    pub elec: f64,
    pub constructible: bool,
    /// Produit fabrique exige pour construire (1 consomme par niveau), "" = aucun.
    pub produit: &'static str,
}

/// Cout : credits, nourriture, minerai commun, (ancien petrole, compte en
/// minerai commun), minerai radioactif, minerai rare.
/// Cout d'un batiment ou d'une unite. Reequilibrage du 2026-10-05 (simulation
/// d'une heure : credits toujours a zero, minerai commun entasse) : 40 % du
/// cout en credits est paye en minerai commun (1 minerai pour 2 credits).
/// La nourriture a ete retiree du jeu : son ancien cout est ignore.
const fn r(cr: f64, no: f64, me: f64, pe: f64, ur: f64, tr: f64) -> Res {
    let _ = no;
    [cr * 0.6, 0.0, me + pe + cr * 0.2, 0.0, ur, tr]
}

pub const BATIMENTS: &[BatDef] = &[
    BatDef { id: "capitale", nom: "Capitale", icone: "landmark", categorie: "Administration",
        desc: "Cœur de la nation et son unique centre administratif : revenus de base, électricité, recherche, troupes et influence ; chaque niveau renforce l'administration. Si elle tombe, le gouvernement se replie ailleurs.",
        cout: r(900.0, 0.0, 300.0, 0.0, 0.0, 0.0), temps: 60.0, tech: "", depot: D_AUCUN, cote: false, elec: 30.0, constructible: false, produit: "" },
    BatDef { id: "ville", nom: "Ville", icone: "city", categorie: "Administration",
        desc: "Loge la population (+140 k par niveau), rapporte des impôts et augmente le maximum de troupes.",
        cout: r(220.0, 40.0, 60.0, 0.0, 0.0, 0.0), temps: 40.0, tech: "", depot: D_AUCUN, cote: false, elec: -3.0, constructible: true, produit: "" },
    BatDef { id: "ambassade", nom: "Ambassade", icone: "handshake", categorie: "Administration",
        desc: "Produit beaucoup d'influence et protège contre l'espionnage adverse.",
        cout: r(350.0, 0.0, 60.0, 0.0, 0.0, 20.0), temps: 60.0, tech: "dip_ambassades", depot: D_AUCUN, cote: false, elec: -2.0, constructible: true, produit: "" },
    BatDef { id: "commissariat", nom: "Commissariat", icone: "building-shield", categorie: "Administration",
        desc: "Garde la population en ordre : chaque niveau réduit de 15 % le risque de révolte (jusqu'à -90 %), affaiblit les révoltes qui éclatent et aide vos soldats à les mater.",
        cout: r(350.0, 0.0, 90.0, 0.0, 0.0, 0.0), temps: 45.0, tech: "", depot: D_AUCUN, cote: false, elec: -2.0, constructible: true, produit: "" },
    BatDef { id: "mine", nom: "Mine de minerais", icone: "person-digging", categorie: "Production",
        desc: "Extrait des minerais d'un filon : fer, cuivre, bauxite, charbon (+25/min par niveau).",
        cout: r(160.0, 0.0, 20.0, 0.0, 0.0, 0.0), temps: 30.0, tech: "", depot: D_METAL, cote: false, elec: -2.0, constructible: true, produit: "" },
    BatDef { id: "puits_petrole", nom: "Puits de pétrole", icone: "oil-well", categorie: "Production",
        desc: "Se construit sur un gisement de pétrole. Le pétrole extrait est vendu : +25 crédits/min par niveau.",
        cout: r(300.0, 0.0, 90.0, 0.0, 0.0, 0.0), temps: 40.0, tech: "", depot: D_PETROLE, cote: false, elec: -2.0, constructible: true, produit: "" },
    BatDef { id: "mine_uranium", nom: "Mine d'uranium", icone: "radiation", categorie: "Production",
        desc: "Extrait de l'uranium (+8/min par niveau). Indispensable au nucléaire.",
        cout: r(500.0, 0.0, 180.0, 40.0, 0.0, 0.0), temps: 70.0, tech: "", depot: D_URANIUM, cote: false, elec: -4.0, constructible: true, produit: "" },
    BatDef { id: "extracteur_tr", nom: "Mine de minéraux rares", icone: "gem", categorie: "Production",
        desc: "Extrait des minéraux rares (+8/min par niveau) : terres rares, lithium, cobalt, métaux précieux, nécessaires à l'électronique.",
        cout: r(550.0, 0.0, 200.0, 50.0, 0.0, 0.0), temps: 70.0, tech: "", depot: D_TERRES_RARES, cote: false, elec: -5.0, constructible: true, produit: "" },
    BatDef { id: "carriere", nom: "Carrière", icone: "mountain", categorie: "Production",
        desc: "Se construit n'importe où. Extrait des minerais du sol (+10/min par niveau), ou la richesse du gisement sur lequel elle est posée (minéraux rares ou uranium +4/min, météorite +1/min), moins qu'une vraie mine.",
        cout: r(140.0, 0.0, 30.0, 0.0, 0.0, 0.0), temps: 25.0, tech: "", depot: D_AUCUN, cote: false, elec: -1.0, constructible: true, produit: "" },
    BatDef { id: "foreuse", nom: "Foreuse de météorite", icone: "meteor", categorie: "Production",
        desc: "Extrait des fragments de météorite d'un cratère (+2/min par niveau). Les éléments qu'on en tire se désintègrent vite.",
        cout: r(2500.0, 0.0, 800.0, 200.0, 50.0, 80.0), temps: 150.0, tech: "", depot: D_METEORITE, cote: false, elec: -15.0, constructible: true, produit: "" },
    BatDef { id: "raffinerie", nom: "Raffinerie", icone: "flask-vial", categorie: "Industrie",
        desc: "Transforme les minerais en n'importe lequel des 118 éléments du tableau périodique. Chaque niveau raffine plus vite.",
        cout: r(450.0, 0.0, 200.0, 40.0, 0.0, 0.0), temps: 50.0, tech: "", depot: D_AUCUN, cote: false, elec: -6.0, constructible: true, produit: "" },
    BatDef { id: "centrale_thermique", nom: "Centrale thermique", icone: "fire-flame-curved", categorie: "Énergie",
        desc: "Produit +45 d'électricité par niveau en brûlant 3 minerais/min par niveau (charbon).",
        cout: r(260.0, 0.0, 120.0, 20.0, 0.0, 0.0), temps: 40.0, tech: "", depot: D_AUCUN, cote: false, elec: 45.0, constructible: true, produit: "" },
    BatDef { id: "parc_solaire", nom: "Parc solaire", icone: "solar-panel", categorie: "Énergie",
        desc: "Électricité propre : +22 par niveau, sans combustible.",
        cout: r(320.0, 0.0, 80.0, 0.0, 0.0, 10.0), temps: 45.0, tech: "eco_energies", depot: D_AUCUN, cote: false, elec: 22.0, constructible: true, produit: "" },
    BatDef { id: "centrale_nucleaire", nom: "Centrale nucléaire", icone: "atom", categorie: "Énergie",
        desc: "Beaucoup d'électricité, en consommant de l'uranium enrichi. Sans la technologie Nucléaire civil : 25 % de risque d'accident à chaque mise en service (nuage radioactif).",
        cout: r(1400.0, 0.0, 500.0, 0.0, 40.0, 30.0), temps: 120.0, tech: "", depot: D_AUCUN, cote: false, elec: 170.0, constructible: true, produit: "" },
    BatDef { id: "enrichissement", nom: "Centre d'enrichissement", icone: "flask-vial", categorie: "Énergie",
        desc: "Enrichit l'uranium (extrait ou acheté) : 1,5 uranium donne 1 uranium enrichi, par minute et par niveau. Indispensable aux centrales et aux bombes nucléaires.",
        cout: r(600.0, 0.0, 250.0, 40.0, 0.0, 10.0), temps: 70.0, tech: "", depot: D_AUCUN, cote: false, elec: -10.0, constructible: true, produit: "" },
    BatDef { id: "usine", nom: "Complexe industriel", icone: "industry", categorie: "Industrie",
        desc: "Table de fabrication : assemble tous les produits à partir des éléments raffinés (son niveau fixe la complexité des recettes, niveau 8 : le trou noir). Aussi +12 % de vitesse de construction par niveau.",
        cout: r(380.0, 0.0, 160.0, 20.0, 0.0, 0.0), temps: 55.0, tech: "", depot: D_AUCUN, cote: false, elec: -8.0, constructible: true, produit: "" },
    BatDef { id: "laboratoire", nom: "Laboratoire", icone: "flask", categorie: "Industrie",
        desc: "Produit des points de recherche (+15/min par niveau) et fait parfois une percée.",
        cout: r(300.0, 0.0, 90.0, 0.0, 0.0, 0.0), temps: 45.0, tech: "", depot: D_AUCUN, cote: false, elec: -6.0, constructible: true, produit: "" },
    BatDef { id: "entrepot", nom: "Entrepôt", icone: "warehouse", categorie: "Industrie",
        desc: "Augmente la capacité de stockage de toutes les ressources (+4 000 par niveau).",
        cout: r(150.0, 0.0, 70.0, 0.0, 0.0, 0.0), temps: 30.0, tech: "", depot: D_AUCUN, cote: false, elec: 0.0, constructible: true, produit: "" },
    BatDef { id: "centre_commercial", nom: "Centre commercial", icone: "cart-shopping", categorie: "Économie",
        desc: "Là où les habitants dépensent leur salaire : +12 crédits/min d'activité par niveau et +5 % d'activité pour tous les commerces et services. La TVA en prélève sa part.",
        cout: r(400.0, 0.0, 120.0, 0.0, 0.0, 0.0), temps: 50.0, tech: "", depot: D_AUCUN, cote: false, elec: -3.0, constructible: true, produit: "" },
    BatDef { id: "hopital", nom: "Hôpital", icone: "hospital", categorie: "Économie",
        desc: "+10 % de naissances par niveau (jusqu'à +80 %), moins de décès, et +30 k habitants de capacité.",
        cout: r(280.0, 30.0, 80.0, 0.0, 0.0, 0.0), temps: 45.0, tech: "eco_sante", depot: D_AUCUN, cote: false, elec: -4.0, constructible: true, produit: "" },
    BatDef { id: "caserne", nom: "Caserne", icone: "person-military-rifle", categorie: "Militaire",
        desc: "Forme l'infanterie et les forces spéciales. Chaque niveau accélère l'entraînement de 25 %.",
        cout: r(200.0, 40.0, 80.0, 0.0, 0.0, 0.0), temps: 35.0, tech: "", depot: D_AUCUN, cote: false, elec: -2.0, constructible: true, produit: "" },
    BatDef { id: "usine_blindes", nom: "Usine de blindés", icone: "truck-monster", categorie: "Militaire",
        desc: "Produit véhicules blindés, chars, artillerie et DCA mobile.",
        cout: r(500.0, 0.0, 260.0, 40.0, 0.0, 0.0), temps: 70.0, tech: "mil_blindes", depot: D_AUCUN, cote: false, elec: -10.0, constructible: true, produit: "" },
    BatDef { id: "aeroport", nom: "Base aérienne", icone: "plane-departure", categorie: "Militaire",
        desc: "Produit et abrite les avions ; point de départ des missions aériennes.",
        cout: r(700.0, 0.0, 300.0, 120.0, 0.0, 10.0), temps: 90.0, tech: "mil_aviation", depot: D_AUCUN, cote: false, elec: -10.0, constructible: true, produit: "" },
    BatDef { id: "port", nom: "Chantier naval", icone: "anchor", categorie: "Militaire",
        desc: "Construit la flotte. Doit être bâti sur une côte.",
        cout: r(600.0, 0.0, 320.0, 60.0, 0.0, 0.0), temps: 80.0, tech: "mil_marine", depot: D_AUCUN, cote: true, elec: -8.0, constructible: true, produit: "" },
    BatDef { id: "silo", nom: "Silo à missiles", icone: "rocket", categorie: "Militaire",
        desc: "Assemble et lance les missiles de croisière, balistiques, hypersoniques et intercontinentaux.",
        cout: r(1200.0, 0.0, 500.0, 100.0, 0.0, 40.0), temps: 120.0, tech: "mil_missiles", depot: D_AUCUN, cote: false, elec: -12.0, constructible: true, produit: "" },
    BatDef { id: "centre_spatial", nom: "Centre spatial", icone: "satellite", categorie: "Défense",
        desc: "Lance vos satellites : observation, guidage des missiles, alerte. Deux satellites par niveau, six au plus.",
        cout: r(6000.0, 0.0, 1800.0, 400.0, 0.0, 120.0), temps: 300.0, tech: "ind_spatial", depot: D_AUCUN, cote: false, elec: -25.0, constructible: true, produit: "" },
    BatDef { id: "defense_aa", nom: "Batterie sol-air", icone: "crosshairs", categorie: "Défense",
        desc: "Abat les avions dans un rayon de 2 cases et intercepte les missiles dans un rayon de 3 cases.",
        cout: r(450.0, 0.0, 200.0, 20.0, 0.0, 15.0), temps: 55.0, tech: "mil_dca", depot: D_AUCUN, cote: false, elec: -6.0, constructible: true, produit: "" },
    BatDef { id: "batterie_cotiere", nom: "Batterie côtière", icone: "tower-observation", categorie: "Défense",
        desc: "Lance vos missiles antinavires (Exocet, Harpoon, Oniks, BrahMos) depuis la côte. Doit être bâtie sur une côte.",
        cout: r(650.0, 0.0, 280.0, 40.0, 0.0, 15.0), temps: 70.0, tech: "mil_marine", depot: D_AUCUN, cote: true, elec: -6.0, constructible: true, produit: "" },
    BatDef { id: "site_antimissile", nom: "Site antimissile", icone: "satellite-dish", categorie: "Défense",
        desc: "Radar géant et lanceurs fixes : produit et tire les intercepteurs THAAD et GBI.",
        cout: r(2500.0, 0.0, 900.0, 200.0, 0.0, 60.0), temps: 180.0, tech: "mil_bouclier", depot: D_AUCUN, cote: false, elec: -20.0, constructible: true, produit: "" },
    BatDef { id: "fort", nom: "Fortifications", icone: "chess-rook", categorie: "Défense",
        desc: "+30 % de défense par niveau pour les troupes sur la case, et ralentit les assaillants.",
        cout: r(250.0, 0.0, 180.0, 0.0, 0.0, 0.0), temps: 45.0, tech: "", depot: D_AUCUN, cote: false, elec: 0.0, constructible: true, produit: "" },
    BatDef { id: "centrale_fusion", nom: "Centrale à fusion", icone: "sun", categorie: "Énergie",
        desc: "Énorme quantité d'électricité propre (+450 par niveau), sans combustible. Exige un réacteur à fusion fabriqué (consommé à chaque niveau).",
        cout: r(3000.0, 0.0, 1200.0, 200.0, 0.0, 150.0), temps: 240.0, tech: "", depot: D_AUCUN, cote: false, elec: 450.0, constructible: true, produit: "reacteur_fusion" },
    BatDef { id: "labo_quantique", nom: "Laboratoire quantique", icone: "brain", categorie: "Industrie",
        desc: "Recherche fulgurante : +90 points/min par niveau. Exige un ordinateur quantique fabriqué (consommé à chaque niveau).",
        cout: r(2500.0, 0.0, 800.0, 300.0, 0.0, 120.0), temps: 200.0, tech: "", depot: D_AUCUN, cote: false, elec: -40.0, constructible: true, produit: "ordinateur_quantique" },
    BatDef { id: "radar", nom: "Station radar", icone: "satellite-dish", categorie: "Défense",
        desc: "Vision dans un rayon de 10 par niveau. Détecte les unités furtives.",
        cout: r(380.0, 0.0, 120.0, 0.0, 0.0, 20.0), temps: 50.0, tech: "mil_radar", depot: D_AUCUN, cote: false, elec: -5.0, constructible: true, produit: "" },
];

pub fn bat(id: &str) -> Option<&'static BatDef> {
    BATIMENTS.iter().find(|b| b.id == id)
}

// ── Unites ────────────────────────────────────────────────────────
pub const DOM_TERRE: &str = "terre";
pub const DOM_AIR: &str = "air";
pub const DOM_MER: &str = "mer";
pub const DOM_MISSILE: &str = "missile";
/// Lanceurs mobiles : a deployer sur une case avant de tirer (missiles.rs).
pub const DOM_LANCEUR: &str = "lanceur";

#[derive(Serialize)]
pub struct UniteDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub domaine: &'static str,
    pub desc: &'static str,
    pub att_sol: f64,
    pub att_air: f64,
    pub att_mer: f64,
    pub defense: f64,
    pub pv: f64,
    /// Cases par minute (avions : vitesse de mission).
    pub vitesse: f64,
    /// Portee de bombardement / rayon d'action / portee missile (cases).
    pub portee: f64,
    pub cout: Res,
    /// Entretien par minute : credits, nourriture, et un ancien entretien en
    /// petrole, desormais paye en credits (x6).
    pub entretien: [f64; 3],
    pub temps: f64,
    pub batiment: &'static str,
    pub tech: &'static str,
    pub furtif: bool,
    pub puissance: f64,
    /// Produit fabrique consomme pour chaque unite produite, "" = aucun.
    pub produit: &'static str,
}

pub const UNITES: &[UniteDef] = &[
    UniteDef { id: "infanterie", nom: "Infanterie", icone: "person-rifle", domaine: DOM_TERRE,
        desc: "Troupes polyvalentes, peu coûteuses, solides en défense.",
        att_sol: 10.0, att_air: 2.0, att_mer: 0.0, defense: 14.0, pv: 100.0, vitesse: 3.0, portee: 0.0,
        cout: r(60.0, 20.0, 5.0, 0.0, 0.0, 0.0), entretien: [0.4, 0.3, 0.0], temps: 12.0,
        batiment: "caserne", tech: "", furtif: false, puissance: 1.0, produit: "" },
    UniteDef { id: "forces_speciales", nom: "Forces spéciales", icone: "user-secret", domaine: DOM_TERRE,
        desc: "Unités d'élite furtives : invisibles sans radar, redoutables en attaque.",
        att_sol: 26.0, att_air: 4.0, att_mer: 0.0, defense: 16.0, pv: 110.0, vitesse: 4.5, portee: 0.0,
        cout: r(180.0, 30.0, 20.0, 0.0, 0.0, 5.0), entretien: [1.2, 0.4, 0.0], temps: 30.0,
        batiment: "caserne", tech: "mil_forces_speciales", furtif: true, puissance: 3.0, produit: "" },
    UniteDef { id: "exosoldat", nom: "Fantassin en exosquelette", icone: "user-astronaut", domaine: DOM_TERRE,
        desc: "Infanterie lourde : la force d'un blindé, la souplesse d'un fantassin. Chaque unité consomme un exosquelette fabriqué.",
        att_sol: 30.0, att_air: 6.0, att_mer: 0.0, defense: 30.0, pv: 180.0, vitesse: 4.0, portee: 0.0,
        cout: r(120.0, 20.0, 20.0, 0.0, 0.0, 0.0), entretien: [0.8, 0.3, 0.0], temps: 20.0,
        batiment: "caserne", tech: "", furtif: false, puissance: 4.0, produit: "exosquelette" },
    UniteDef { id: "androide", nom: "Soldats androïdes", icone: "robot", domaine: DOM_TERRE,
        desc: "Ne dorment pas, ne reculent pas : attaque et défense redoutables. Chaque unité consomme des soldats androïdes fabriqués.",
        att_sol: 55.0, att_air: 15.0, att_mer: 0.0, defense: 50.0, pv: 260.0, vitesse: 5.0, portee: 0.0,
        cout: r(200.0, 0.0, 40.0, 20.0, 0.0, 10.0), entretien: [1.0, 0.0, 0.0], temps: 25.0,
        batiment: "caserne", tech: "", furtif: false, puissance: 8.0, produit: "androide" },
    UniteDef { id: "blinde_leger", nom: "Véhicule blindé", icone: "truck-field", domaine: DOM_TERRE,
        desc: "Rapide et bien protégé, idéal pour exploiter une percée.",
        att_sol: 18.0, att_air: 3.0, att_mer: 0.0, defense: 18.0, pv: 160.0, vitesse: 6.0, portee: 0.0,
        cout: r(140.0, 0.0, 45.0, 10.0, 0.0, 0.0), entretien: [0.8, 0.0, 0.3], temps: 20.0,
        batiment: "usine_blindes", tech: "mil_blindes", furtif: false, puissance: 2.4, produit: "" },
    UniteDef { id: "char", nom: "Char ancien", icone: "tank", domaine: DOM_TERRE,
        desc: "Le fer de lance des offensives terrestres.",
        att_sol: 40.0, att_air: 2.0, att_mer: 0.0, defense: 32.0, pv: 280.0, vitesse: 4.0, portee: 0.0,
        cout: r(280.0, 0.0, 100.0, 20.0, 0.0, 0.0), entretien: [1.6, 0.0, 0.8], temps: 32.0,
        batiment: "usine_blindes", tech: "mil_blindes_lourds", furtif: false, puissance: 5.5, produit: "" },
    UniteDef { id: "artillerie", nom: "Artillerie", icone: "bomb", domaine: DOM_TERRE,
        desc: "Bombarde une case jusqu'à 2 cases de distance sans riposte. Fragile au contact.",
        att_sol: 36.0, att_air: 0.0, att_mer: 8.0, defense: 6.0, pv: 90.0, vitesse: 2.5, portee: 2.0,
        cout: r(220.0, 0.0, 80.0, 10.0, 0.0, 0.0), entretien: [1.0, 0.0, 0.3], temps: 25.0,
        batiment: "usine_blindes", tech: "mil_artillerie", furtif: false, puissance: 3.5, produit: "" },
    UniteDef { id: "dca_mobile", nom: "DCA mobile", icone: "crosshairs", domaine: DOM_TERRE,
        desc: "Accompagne l'armée et abat les avions qui attaquent sa case.",
        att_sol: 6.0, att_air: 38.0, att_mer: 0.0, defense: 12.0, pv: 120.0, vitesse: 4.0, portee: 0.0,
        cout: r(200.0, 0.0, 70.0, 10.0, 0.0, 5.0), entretien: [0.9, 0.0, 0.2], temps: 22.0,
        batiment: "usine_blindes", tech: "mil_dca", furtif: false, puissance: 2.5, produit: "" },
    UniteDef { id: "chasseur", nom: "Chasseur léger", icone: "jet-fighter", domaine: DOM_AIR,
        desc: "Supériorité aérienne : escorte les raids et intercepte les avions ennemis autour de sa base.",
        att_sol: 10.0, att_air: 46.0, att_mer: 8.0, defense: 20.0, pv: 160.0, vitesse: 39.0, portee: 13.5,
        cout: r(420.0, 0.0, 120.0, 40.0, 0.0, 10.0), entretien: [2.0, 0.0, 1.0], temps: 35.0,
        batiment: "aeroport", tech: "mil_aviation", furtif: false, puissance: 6.0, produit: "" },
    UniteDef { id: "chasseur_furtif", nom: "Chasseur furtif", icone: "jet-fighter-up", domaine: DOM_AIR,
        desc: "Invisible aux radars classiques, domine le ciel. Chaque appareil consomme un chasseur furtif fabriqué.",
        att_sol: 24.0, att_air: 70.0, att_mer: 14.0, defense: 30.0, pv: 190.0, vitesse: 46.8, portee: 18.0,
        cout: r(500.0, 0.0, 100.0, 40.0, 0.0, 20.0), entretien: [2.2, 0.0, 1.0], temps: 40.0,
        batiment: "aeroport", tech: "", furtif: true, puissance: 11.0, produit: "chasseur_furtif" },
    UniteDef { id: "helicoptere", nom: "Hélicoptère d'attaque", icone: "helicopter", domaine: DOM_AIR,
        desc: "Appui rapproché dévastateur contre les blindés, rayon d'action court.",
        att_sol: 34.0, att_air: 6.0, att_mer: 12.0, defense: 14.0, pv: 150.0, vitesse: 23.4, portee: 7.5,
        cout: r(330.0, 0.0, 85.0, 25.0, 0.0, 5.0), entretien: [1.6, 0.0, 0.8], temps: 30.0,
        batiment: "aeroport", tech: "mil_aviation", furtif: false, puissance: 5.0, produit: "" },
    UniteDef { id: "bombardier", nom: "Bombardier", icone: "plane", domaine: DOM_AIR,
        desc: "Frappes lourdes sur les troupes et les infrastructures, longue portée.",
        att_sol: 70.0, att_air: 4.0, att_mer: 30.0, defense: 18.0, pv: 220.0, vitesse: 28.6, portee: 21.0,
        cout: r(700.0, 0.0, 220.0, 80.0, 0.0, 15.0), entretien: [3.0, 0.0, 1.6], temps: 50.0,
        batiment: "aeroport", tech: "mil_bombardiers", furtif: false, puissance: 9.0, produit: "" },
    UniteDef { id: "drone", nom: "Drone armé", icone: "plane-up", domaine: DOM_AIR,
        desc: "Frappes de précision bon marché, sans pilote.",
        att_sol: 26.0, att_air: 0.0, att_mer: 10.0, defense: 6.0, pv: 70.0, vitesse: 26.0, portee: 16.5,
        cout: r(160.0, 0.0, 40.0, 10.0, 0.0, 12.0), entretien: [0.6, 0.0, 0.2], temps: 18.0,
        batiment: "aeroport", tech: "mil_drones", furtif: false, puissance: 2.5, produit: "" },
    UniteDef { id: "fregate", nom: "Frégate", icone: "ship", domaine: DOM_MER,
        desc: "Navire d'escorte polyvalent, efficace contre les avions.",
        att_sol: 8.0, att_air: 22.0, att_mer: 26.0, defense: 22.0, pv: 320.0, vitesse: 5.0, portee: 0.0,
        cout: r(480.0, 0.0, 200.0, 40.0, 0.0, 0.0), entretien: [2.0, 0.2, 0.8], temps: 40.0,
        batiment: "port", tech: "mil_marine", furtif: false, puissance: 6.0, produit: "" },
    UniteDef { id: "destroyer", nom: "Destroyer", icone: "ship", domaine: DOM_MER,
        desc: "Puissant navire de ligne, bombarde les côtes à 2 cases.",
        att_sol: 26.0, att_air: 18.0, att_mer: 44.0, defense: 30.0, pv: 520.0, vitesse: 5.5, portee: 2.0,
        cout: r(800.0, 0.0, 360.0, 70.0, 0.0, 10.0), entretien: [3.0, 0.3, 1.4], temps: 60.0,
        batiment: "port", tech: "mil_marine_lourde", furtif: false, puissance: 10.0, produit: "" },
    UniteDef { id: "sous_marin", nom: "Sous-marin", icone: "water", domaine: DOM_MER,
        desc: "Chasseur furtif des mers : invisible sans radar, dévastateur contre les navires.",
        att_sol: 0.0, att_air: 0.0, att_mer: 60.0, defense: 20.0, pv: 300.0, vitesse: 4.5, portee: 0.0,
        cout: r(750.0, 0.0, 300.0, 40.0, 0.0, 20.0), entretien: [2.6, 0.2, 0.6], temps: 55.0,
        batiment: "port", tech: "mil_marine_lourde", furtif: true, puissance: 9.0, produit: "" },
    UniteDef { id: "porte_avions", nom: "Porte-avions", icone: "anchor", domaine: DOM_MER,
        desc: "Base aérienne flottante : bombarde jusqu'à 3 cases et protège la flotte.",
        att_sol: 40.0, att_air: 40.0, att_mer: 30.0, defense: 45.0, pv: 1200.0, vitesse: 4.0, portee: 3.0,
        cout: r(2400.0, 0.0, 900.0, 200.0, 0.0, 60.0), entretien: [8.0, 0.8, 3.0], temps: 150.0,
        batiment: "port", tech: "mil_porte_avions", furtif: false, puissance: 30.0, produit: "" },
    UniteDef { id: "missile_croisiere", nom: "Tomahawk", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile de croisière de précision, tiré d'un silo, d'un navire ou d'un sous-marin.",
        att_sol: 450.0, att_air: 0.0, att_mer: 450.0, defense: 0.0, pv: 1.0, vitesse: 20.0, portee: 20.0,
        cout: r(600.0, 0.0, 150.0, 60.0, 0.0, 20.0), entretien: [0.5, 0.0, 0.0], temps: 45.0,
        batiment: "silo", tech: "mil_missiles", furtif: false, puissance: 4.0, produit: "" },
    UniteDef { id: "missile_balistique", nom: "DF-21", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile balistique de moyenne portée, tiré d'un silo ou d'un lanceur stratégique : ravage une case entière. Peut porter une ogive nucléaire.",
        att_sol: 1000.0, att_air: 0.0, att_mer: 1000.0, defense: 0.0, pv: 1.0, vitesse: 40.0, portee: 30.0,
        cout: r(1400.0, 0.0, 400.0, 120.0, 5.0, 40.0), entretien: [1.0, 0.0, 0.0], temps: 90.0,
        batiment: "silo", tech: "mil_balistique", furtif: false, puissance: 10.0, produit: "" },
    UniteDef { id: "missile_nucleaire", nom: "Missile nucléaire", icone: "radiation", domaine: DOM_MISSILE,
        desc: "Porte une charge nucléaire : uranium enrichi ou plutonium (avec des explosifs de mise à feu), ou des ogives nucléaires et des bombes H fabriquées. 5 kg de plutonium rasent un rayon de 20 cases ; plus la charge est grosse, plus le rayon est grand, sans limite : de quoi raser toute la carte. Le cœur de l'explosion devient une terre neutre et irradiée.",
        att_sol: 15000.0, att_air: 0.0, att_mer: 15000.0, defense: 0.0, pv: 1.0, vitesse: 45.0, portee: 999.0,
        cout: r(5000.0, 0.0, 1200.0, 300.0, 0.0, 120.0), entretien: [4.0, 0.0, 0.0], temps: 240.0,
        batiment: "silo", tech: "mil_nucleaire", furtif: false, puissance: 60.0, produit: "" },    UniteDef { id: "himars", nom: "M142 HIMARS", icone: "truck-moving", domaine: DOM_LANCEUR,
        desc: "Lance-roquettes sur camion : tire GMLRS et ATACMS. À déployer sur une de vos cases (1 min d'installation).",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 6.0, pv: 1.0, vitesse: 6.0, portee: 0.0,
        cout: r(450.0, 0.0, 120.0, 30.0, 0.0, 8.0), entretien: [1.2, 0.0, 0.0], temps: 40.0,
        batiment: "usine_blindes", tech: "mil_artillerie", furtif: false, puissance: 3.0, produit: "" },
    UniteDef { id: "tel_iskander", nom: "Lanceur Iskander (9P78)", icone: "truck-moving", domaine: DOM_LANCEUR,
        desc: "Camion lanceur : tire l'Iskander-M et le Kalibr (version terrestre). À déployer (2 min d'installation).",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 6.0, pv: 1.0, vitesse: 5.0, portee: 0.0,
        cout: r(650.0, 0.0, 160.0, 50.0, 0.0, 12.0), entretien: [1.6, 0.0, 0.0], temps: 55.0,
        batiment: "usine_blindes", tech: "mil_missiles", furtif: false, puissance: 4.0, produit: "" },
    UniteDef { id: "tel_strategique", nom: "Lanceur stratégique (TEL)", icone: "truck-moving", domaine: DOM_LANCEUR,
        desc: "Énorme camion à 8 essieux : DF-21, DF-26, DF-17 et RS-24 Yars. Mobile, donc difficile à détruire. À déployer (5 min d'installation).",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 8.0, pv: 1.0, vitesse: 4.0, portee: 0.0,
        cout: r(1500.0, 0.0, 400.0, 100.0, 0.0, 30.0), entretien: [3.0, 0.0, 0.0], temps: 100.0,
        batiment: "usine_blindes", tech: "mil_balistique", furtif: false, puissance: 8.0, produit: "" },
    UniteDef { id: "lanceur_sol_air", nom: "Lanceur sol-air mobile", icone: "truck-moving", domaine: DOM_LANCEUR,
        desc: "Batterie mobile qui tire vos intercepteurs (Tamir, Patriot, Aster, S-400, THAAD) là où vous la déployez (3 min d'installation).",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 8.0, pv: 1.0, vitesse: 5.0, portee: 0.0,
        cout: r(520.0, 0.0, 140.0, 40.0, 0.0, 12.0), entretien: [1.4, 0.0, 0.0], temps: 50.0,
        batiment: "usine_blindes", tech: "mil_dca", furtif: false, puissance: 4.0, produit: "" },
    UniteDef { id: "gmlrs", nom: "GMLRS", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Roquette guidée de précision, courte portée, tirée par HIMARS. Bon marché.",
        att_sol: 180.0, att_air: 0.0, att_mer: 60.0, defense: 0.0, pv: 1.0, vitesse: 30.0, portee: 3.0,
        cout: r(120.0, 0.0, 30.0, 10.0, 0.0, 4.0), entretien: [0.1, 0.0, 0.0], temps: 15.0,
        batiment: "usine_blindes", tech: "mil_artillerie", furtif: false, puissance: 1.0, produit: "" },
    UniteDef { id: "atacms", nom: "ATACMS", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile balistique tactique tiré par HIMARS.",
        att_sol: 380.0, att_air: 0.0, att_mer: 120.0, defense: 0.0, pv: 1.0, vitesse: 50.0, portee: 6.0,
        cout: r(380.0, 0.0, 90.0, 30.0, 0.0, 10.0), entretien: [0.3, 0.0, 0.0], temps: 30.0,
        batiment: "usine_blindes", tech: "mil_missiles", furtif: false, puissance: 2.5, produit: "" },
    UniteDef { id: "iskander", nom: "Iskander-M", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile quasi balistique qui manœuvre en vol : difficile à intercepter.",
        att_sol: 600.0, att_air: 0.0, att_mer: 200.0, defense: 0.0, pv: 1.0, vitesse: 60.0, portee: 9.0,
        cout: r(600.0, 0.0, 140.0, 50.0, 0.0, 18.0), entretien: [0.4, 0.0, 0.0], temps: 40.0,
        batiment: "silo", tech: "mil_missiles", furtif: false, puissance: 4.0, produit: "" },
    UniteDef { id: "scalp", nom: "SCALP-EG / Storm Shadow", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile de croisière furtif tiré d'avion, conçu pour les cibles durcies.",
        att_sol: 520.0, att_air: 0.0, att_mer: 200.0, defense: 0.0, pv: 1.0, vitesse: 22.0, portee: 10.0,
        cout: r(700.0, 0.0, 160.0, 60.0, 0.0, 22.0), entretien: [0.5, 0.0, 0.0], temps: 45.0,
        batiment: "aeroport", tech: "mil_missiles", furtif: false, puissance: 4.5, produit: "" },
    UniteDef { id: "kalibr", nom: "3M-14 Kalibr", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile de croisière tiré de navires, de sous-marins ou d'un lanceur Iskander.",
        att_sol: 450.0, att_air: 0.0, att_mer: 300.0, defense: 0.0, pv: 1.0, vitesse: 20.0, portee: 18.0,
        cout: r(550.0, 0.0, 140.0, 50.0, 0.0, 18.0), entretien: [0.5, 0.0, 0.0], temps: 45.0,
        batiment: "silo", tech: "mil_missiles", furtif: false, puissance: 4.0, produit: "" },
    UniteDef { id: "kh101", nom: "Kh-101", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile de croisière à très longue portée tiré par bombardier.",
        att_sol: 500.0, att_air: 0.0, att_mer: 200.0, defense: 0.0, pv: 1.0, vitesse: 18.0, portee: 30.0,
        cout: r(900.0, 0.0, 200.0, 70.0, 0.0, 25.0), entretien: [0.6, 0.0, 0.0], temps: 60.0,
        batiment: "aeroport", tech: "mil_bombardiers", furtif: false, puissance: 5.0, produit: "" },
    UniteDef { id: "exocet", nom: "Exocet", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile antinavire rasant : coule des navires ennemis près des côtes. Navire, avion ou batterie côtière.",
        att_sol: 250.0, att_air: 0.0, att_mer: 450.0, defense: 0.0, pv: 1.0, vitesse: 25.0, portee: 5.0,
        cout: r(350.0, 0.0, 90.0, 30.0, 0.0, 12.0), entretien: [0.3, 0.0, 0.0], temps: 30.0,
        batiment: "port", tech: "mil_marine", furtif: false, puissance: 3.0, produit: "" },
    UniteDef { id: "harpoon", nom: "Harpoon", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile antinavire : navire, sous-marin, avion ou batterie côtière.",
        att_sol: 250.0, att_air: 0.0, att_mer: 450.0, defense: 0.0, pv: 1.0, vitesse: 25.0, portee: 6.0,
        cout: r(330.0, 0.0, 90.0, 30.0, 0.0, 12.0), entretien: [0.3, 0.0, 0.0], temps: 30.0,
        batiment: "port", tech: "mil_marine", furtif: false, puissance: 3.0, produit: "" },
    UniteDef { id: "oniks", nom: "P-800 Oniks", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile antinavire supersonique : navire, sous-marin ou batterie côtière.",
        att_sol: 350.0, att_air: 0.0, att_mer: 700.0, defense: 0.0, pv: 1.0, vitesse: 45.0, portee: 8.0,
        cout: r(600.0, 0.0, 150.0, 50.0, 0.0, 18.0), entretien: [0.4, 0.0, 0.0], temps: 40.0,
        batiment: "port", tech: "mil_marine_lourde", furtif: false, puissance: 4.5, produit: "" },
    UniteDef { id: "brahmos", nom: "BrahMos", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile antinavire supersonique : navire, avion ou batterie côtière.",
        att_sol: 350.0, att_air: 0.0, att_mer: 700.0, defense: 0.0, pv: 1.0, vitesse: 50.0, portee: 8.0,
        cout: r(650.0, 0.0, 150.0, 50.0, 0.0, 20.0), entretien: [0.4, 0.0, 0.0], temps: 40.0,
        batiment: "port", tech: "mil_marine_lourde", furtif: false, puissance: 4.5, produit: "" },
    UniteDef { id: "df26", nom: "DF-26", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile balistique de portée intermédiaire, tiré d'un silo ou d'un lanceur stratégique. Peut porter une ogive nucléaire.",
        att_sol: 1200.0, att_air: 0.0, att_mer: 1200.0, defense: 0.0, pv: 1.0, vitesse: 45.0, portee: 45.0,
        cout: r(1900.0, 0.0, 500.0, 150.0, 5.0, 50.0), entretien: [1.2, 0.0, 0.0], temps: 110.0,
        batiment: "silo", tech: "mil_balistique", furtif: false, puissance: 12.0, produit: "" },
    UniteDef { id: "minuteman", nom: "Minuteman III", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile intercontinental en silo : portée illimitée. Conçu pour l'ogive nucléaire.",
        att_sol: 1400.0, att_air: 0.0, att_mer: 1400.0, defense: 0.0, pv: 1.0, vitesse: 60.0, portee: 999.0,
        cout: r(3000.0, 0.0, 700.0, 200.0, 10.0, 80.0), entretien: [2.0, 0.0, 0.0], temps: 160.0,
        batiment: "silo", tech: "mil_balistique", furtif: false, puissance: 16.0, produit: "" },
    UniteDef { id: "yars", nom: "RS-24 Yars", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile intercontinental en silo ou sur lanceur mobile. Conçu pour l'ogive nucléaire.",
        att_sol: 1400.0, att_air: 0.0, att_mer: 1400.0, defense: 0.0, pv: 1.0, vitesse: 60.0, portee: 999.0,
        cout: r(3200.0, 0.0, 750.0, 200.0, 10.0, 85.0), entretien: [2.0, 0.0, 0.0], temps: 160.0,
        batiment: "silo", tech: "mil_balistique", furtif: false, puissance: 16.0, produit: "" },
    UniteDef { id: "trident", nom: "Trident II D5", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile intercontinental tiré de sous-marin : invisible jusqu'au lancement.",
        att_sol: 1400.0, att_air: 0.0, att_mer: 1400.0, defense: 0.0, pv: 1.0, vitesse: 60.0, portee: 999.0,
        cout: r(3400.0, 0.0, 750.0, 220.0, 10.0, 90.0), entretien: [2.0, 0.0, 0.0], temps: 170.0,
        batiment: "port", tech: "mil_balistique", furtif: false, puissance: 17.0, produit: "" },
    UniteDef { id: "m51", nom: "M51", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile intercontinental français tiré de sous-marin.",
        att_sol: 1400.0, att_air: 0.0, att_mer: 1400.0, defense: 0.0, pv: 1.0, vitesse: 60.0, portee: 999.0,
        cout: r(3300.0, 0.0, 750.0, 220.0, 10.0, 90.0), entretien: [2.0, 0.0, 0.0], temps: 170.0,
        batiment: "port", tech: "mil_balistique", furtif: false, puissance: 17.0, produit: "" },
    UniteDef { id: "kinzhal", nom: "Kh-47M2 Kinjal", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile hypersonique tiré d'avion : presque impossible à intercepter.",
        att_sol: 800.0, att_air: 0.0, att_mer: 800.0, defense: 0.0, pv: 1.0, vitesse: 120.0, portee: 20.0,
        cout: r(1500.0, 0.0, 350.0, 120.0, 0.0, 45.0), entretien: [1.0, 0.0, 0.0], temps: 80.0,
        batiment: "aeroport", tech: "mil_hypersonique", furtif: false, puissance: 9.0, produit: "" },
    UniteDef { id: "zircon", nom: "3M22 Zircon", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Missile hypersonique antinavire, tiré de navire ou de sous-marin.",
        att_sol: 750.0, att_air: 0.0, att_mer: 1100.0, defense: 0.0, pv: 1.0, vitesse: 120.0, portee: 14.0,
        cout: r(1500.0, 0.0, 350.0, 120.0, 0.0, 45.0), entretien: [1.0, 0.0, 0.0], temps: 80.0,
        batiment: "port", tech: "mil_hypersonique", furtif: false, puissance: 9.0, produit: "" },
    UniteDef { id: "df17", nom: "DF-17", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Planeur hypersonique sur lanceur stratégique. Peut porter une ogive nucléaire.",
        att_sol: 900.0, att_air: 0.0, att_mer: 900.0, defense: 0.0, pv: 1.0, vitesse: 120.0, portee: 26.0,
        cout: r(1800.0, 0.0, 420.0, 140.0, 5.0, 50.0), entretien: [1.1, 0.0, 0.0], temps: 90.0,
        batiment: "silo", tech: "mil_hypersonique", furtif: false, puissance: 10.0, produit: "" },
    UniteDef { id: "avangard", nom: "Avangard", icone: "rocket", domaine: DOM_MISSILE,
        desc: "Planeur hypersonique intercontinental en silo : portée illimitée, quasi inarrêtable.",
        att_sol: 1600.0, att_air: 0.0, att_mer: 1600.0, defense: 0.0, pv: 1.0, vitesse: 150.0, portee: 999.0,
        cout: r(4500.0, 0.0, 1000.0, 300.0, 15.0, 120.0), entretien: [2.5, 0.0, 0.0], temps: 200.0,
        batiment: "silo", tech: "mil_hypersonique", furtif: false, puissance: 20.0, produit: "" },
    UniteDef { id: "tamir", nom: "Tamir (Dôme de fer)", icone: "shield-halved", domaine: DOM_MISSILE,
        desc: "Intercepteur bon marché : abat roquettes, missiles tactiques et de croisière autour de vos batteries sol-air.",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 0.0, pv: 1.0, vitesse: 0.0, portee: 2.0,
        cout: r(60.0, 0.0, 15.0, 5.0, 0.0, 2.0), entretien: [0.05, 0.0, 0.0], temps: 8.0,
        batiment: "defense_aa", tech: "mil_dca", furtif: false, puissance: 0.5, produit: "" },
    UniteDef { id: "pac3", nom: "Patriot PAC-3", icone: "shield-halved", domaine: DOM_MISSILE,
        desc: "Intercepteur polyvalent : croisière, tactiques et balistiques de courte portée.",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 0.0, pv: 1.0, vitesse: 0.0, portee: 3.0,
        cout: r(450.0, 0.0, 100.0, 40.0, 0.0, 15.0), entretien: [0.3, 0.0, 0.0], temps: 30.0,
        batiment: "defense_aa", tech: "mil_dca", furtif: false, puissance: 3.0, produit: "" },
    UniteDef { id: "aster30", nom: "Aster 30 (SAMP/T)", icone: "shield-halved", domaine: DOM_MISSILE,
        desc: "Intercepteur européen, excellent contre les missiles de croisière et antinavires.",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 0.0, pv: 1.0, vitesse: 0.0, portee: 3.0,
        cout: r(420.0, 0.0, 100.0, 40.0, 0.0, 15.0), entretien: [0.3, 0.0, 0.0], temps: 30.0,
        batiment: "defense_aa", tech: "mil_dca", furtif: false, puissance: 3.0, produit: "" },
    UniteDef { id: "s400", nom: "S-400 (48N6)", icone: "shield-halved", domaine: DOM_MISSILE,
        desc: "Intercepteur russe à longue portée de protection.",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 0.0, pv: 1.0, vitesse: 0.0, portee: 4.0,
        cout: r(380.0, 0.0, 90.0, 35.0, 0.0, 14.0), entretien: [0.3, 0.0, 0.0], temps: 30.0,
        batiment: "defense_aa", tech: "mil_dca", furtif: false, puissance: 3.0, produit: "" },
    UniteDef { id: "thaad", nom: "THAAD", icone: "shield-halved", domaine: DOM_MISSILE,
        desc: "Intercepte les missiles balistiques en fin de course. Site antimissile ou lanceur sol-air.",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 0.0, pv: 1.0, vitesse: 0.0, portee: 6.0,
        cout: r(1100.0, 0.0, 250.0, 90.0, 0.0, 30.0), entretien: [0.6, 0.0, 0.0], temps: 60.0,
        batiment: "site_antimissile", tech: "mil_bouclier", furtif: false, puissance: 6.0, produit: "" },
    UniteDef { id: "sm3", nom: "SM-3", icone: "shield-halved", domaine: DOM_MISSILE,
        desc: "Intercepteur tiré de vos destroyers et frégates : protège vos côtes contre les balistiques.",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 0.0, pv: 1.0, vitesse: 0.0, portee: 8.0,
        cout: r(1000.0, 0.0, 240.0, 80.0, 0.0, 28.0), entretien: [0.6, 0.0, 0.0], temps: 60.0,
        batiment: "port", tech: "mil_bouclier", furtif: false, puissance: 6.0, produit: "" },
    UniteDef { id: "gbi", nom: "GBI", icone: "shield-halved", domaine: DOM_MISSILE,
        desc: "Intercepteur exoatmosphérique : défend tout le pays contre les missiles intercontinentaux.",
        att_sol: 0.0, att_air: 0.0, att_mer: 0.0, defense: 0.0, pv: 1.0, vitesse: 0.0, portee: 999.0,
        cout: r(4000.0, 0.0, 900.0, 300.0, 0.0, 100.0), entretien: [2.0, 0.0, 0.0], temps: 180.0,
        batiment: "site_antimissile", tech: "mil_bouclier", furtif: false, puissance: 15.0, produit: "" },
    // ── Modeles reels (meme famille qu'une unite generique : FAMILLES) ──
    UniteDef { id: "f16", nom: "F-16 Fighting Falcon", icone: "jet-fighter", domaine: DOM_AIR,
        desc: "Chasseur américain à tout faire : le meilleur rapport qualité-prix du ciel.",
        att_sol: 18.0, att_air: 42.0, att_mer: 8.0, defense: 19.0, pv: 155.0, vitesse: 38.0, portee: 14.0,
        cout: r(460.0, 0.0, 115.0, 35.0, 0.0, 8.0), entretien: [1.9, 0.0, 1.0], temps: 34.0,
        batiment: "aeroport", tech: "mil_aviation", furtif: false, puissance: 6.4, produit: "" },
    UniteDef { id: "a10", nom: "A-10 Thunderbolt II", icone: "jet-fighter", domaine: DOM_AIR,
        desc: "Un canon avec des ailes autour : redoutable contre les chars, fragile face aux chasseurs.",
        att_sol: 54.0, att_air: 4.0, att_mer: 6.0, defense: 26.0, pv: 240.0, vitesse: 22.0, portee: 9.0,
        cout: r(520.0, 0.0, 160.0, 45.0, 0.0, 5.0), entretien: [2.2, 0.0, 1.0], temps: 36.0,
        batiment: "aeroport", tech: "mil_aviation", furtif: false, puissance: 7.0, produit: "" },
    UniteDef { id: "su35", nom: "Su-35", icone: "jet-fighter", domaine: DOM_AIR,
        desc: "Chasseur russe très agile : maître du combat aérien.",
        att_sol: 18.0, att_air: 58.0, att_mer: 14.0, defense: 23.0, pv: 175.0, vitesse: 42.0, portee: 16.0,
        cout: r(680.0, 0.0, 170.0, 55.0, 0.0, 16.0), entretien: [2.8, 0.0, 1.4], temps: 42.0,
        batiment: "aeroport", tech: "mil_aviation", furtif: false, puissance: 8.6, produit: "" },
    UniteDef { id: "rafale", nom: "Rafale", icone: "jet-fighter", domaine: DOM_AIR,
        desc: "Chasseur français polyvalent : air, sol et mer dans la même mission.",
        att_sol: 28.0, att_air: 54.0, att_mer: 24.0, defense: 27.0, pv: 175.0, vitesse: 40.0, portee: 17.0,
        cout: r(820.0, 0.0, 185.0, 60.0, 0.0, 24.0), entretien: [3.0, 0.0, 1.3], temps: 46.0,
        batiment: "aeroport", tech: "mil_aviation", furtif: false, puissance: 9.8, produit: "" },
    UniteDef { id: "eurofighter", nom: "Eurofighter Typhoon", icone: "jet-fighter", domaine: DOM_AIR,
        desc: "Intercepteur européen : grimpe vite, frappe le premier.",
        att_sol: 16.0, att_air: 64.0, att_mer: 10.0, defense: 28.0, pv: 175.0, vitesse: 43.0, portee: 15.0,
        cout: r(780.0, 0.0, 180.0, 60.0, 0.0, 22.0), entretien: [3.0, 0.0, 1.4], temps: 45.0,
        batiment: "aeroport", tech: "mil_aviation", furtif: false, puissance: 9.2, produit: "" },
    UniteDef { id: "f35", nom: "F-35 Lightning II", icone: "jet-fighter-up", domaine: DOM_AIR,
        desc: "Chasseur furtif américain : voit tout, n'est vu de personne.",
        att_sol: 38.0, att_air: 60.0, att_mer: 18.0, defense: 32.0, pv: 185.0, vitesse: 39.0, portee: 16.0,
        cout: r(1500.0, 0.0, 260.0, 110.0, 0.0, 55.0), entretien: [4.2, 0.0, 1.8], temps: 70.0,
        batiment: "aeroport", tech: "mil_bombardiers", furtif: true, puissance: 14.0, produit: "" },
    UniteDef { id: "su57", nom: "Su-57", icone: "jet-fighter-up", domaine: DOM_AIR,
        desc: "Chasseur furtif russe : rapide et de grande autonomie.",
        att_sol: 30.0, att_air: 68.0, att_mer: 16.0, defense: 29.0, pv: 190.0, vitesse: 47.0, portee: 19.0,
        cout: r(1380.0, 0.0, 250.0, 100.0, 0.0, 48.0), entretien: [4.0, 0.0, 1.8], temps: 68.0,
        batiment: "aeroport", tech: "mil_bombardiers", furtif: true, puissance: 13.2, produit: "" },
    UniteDef { id: "j20", nom: "J-20", icone: "jet-fighter-up", domaine: DOM_AIR,
        desc: "Chasseur furtif chinois : l'intercepteur à long rayon d'action.",
        att_sol: 22.0, att_air: 74.0, att_mer: 10.0, defense: 28.0, pv: 185.0, vitesse: 45.0, portee: 21.0,
        cout: r(1350.0, 0.0, 240.0, 100.0, 0.0, 50.0), entretien: [3.9, 0.0, 1.8], temps: 66.0,
        batiment: "aeroport", tech: "mil_bombardiers", furtif: true, puissance: 13.0, produit: "" },
    UniteDef { id: "apache", nom: "AH-64 Apache", icone: "helicopter", domaine: DOM_AIR,
        desc: "Hélicoptère américain chasseur de chars.",
        att_sol: 46.0, att_air: 8.0, att_mer: 10.0, defense: 16.0, pv: 160.0, vitesse: 22.0, portee: 8.0,
        cout: r(470.0, 0.0, 120.0, 35.0, 0.0, 8.0), entretien: [2.1, 0.0, 1.0], temps: 38.0,
        batiment: "aeroport", tech: "mil_aviation", furtif: false, puissance: 6.8, produit: "" },
    UniteDef { id: "ka52", nom: "Ka-52 Alligator", icone: "helicopter", domaine: DOM_AIR,
        desc: "Hélicoptère russe à double rotor, à l'aise aussi au-dessus de la mer.",
        att_sol: 40.0, att_air: 12.0, att_mer: 18.0, defense: 15.0, pv: 155.0, vitesse: 25.0, portee: 8.5,
        cout: r(440.0, 0.0, 110.0, 32.0, 0.0, 8.0), entretien: [2.0, 0.0, 1.0], temps: 36.0,
        batiment: "aeroport", tech: "mil_aviation", furtif: false, puissance: 6.4, produit: "" },
    UniteDef { id: "tb2", nom: "Bayraktar TB2", icone: "plane-up", domaine: DOM_AIR,
        desc: "Drone turc bon marché : l'arme des petites armées.",
        att_sol: 20.0, att_air: 0.0, att_mer: 8.0, defense: 5.0, pv: 60.0, vitesse: 20.0, portee: 13.0,
        cout: r(115.0, 0.0, 28.0, 8.0, 0.0, 9.0), entretien: [0.4, 0.0, 0.1], temps: 14.0,
        batiment: "aeroport", tech: "mil_drones", furtif: false, puissance: 2.0, produit: "" },
    UniteDef { id: "reaper", nom: "MQ-9 Reaper", icone: "plane-up", domaine: DOM_AIR,
        desc: "Drone américain endurant : tourne des heures avant de frapper.",
        att_sol: 40.0, att_air: 0.0, att_mer: 14.0, defense: 7.0, pv: 85.0, vitesse: 26.0, portee: 22.0,
        cout: r(270.0, 0.0, 65.0, 20.0, 0.0, 20.0), entretien: [0.9, 0.0, 0.3], temps: 25.0,
        batiment: "aeroport", tech: "mil_drones", furtif: false, puissance: 4.0, produit: "" },
    UniteDef { id: "b52", nom: "B-52 Stratofortress", icone: "plane", domaine: DOM_AIR,
        desc: "Bombardier américain : une montagne de bombes, à l'autre bout du monde.",
        att_sol: 98.0, att_air: 2.0, att_mer: 36.0, defense: 16.0, pv: 270.0, vitesse: 25.0, portee: 30.0,
        cout: r(1150.0, 0.0, 340.0, 120.0, 0.0, 18.0), entretien: [4.4, 0.0, 2.4], temps: 75.0,
        batiment: "aeroport", tech: "mil_bombardiers", furtif: false, puissance: 13.0, produit: "" },
    UniteDef { id: "tu160", nom: "Tu-160", icone: "plane", domaine: DOM_AIR,
        desc: "Le plus rapide des bombardiers lourds.",
        att_sol: 100.0, att_air: 4.0, att_mer: 40.0, defense: 20.0, pv: 250.0, vitesse: 46.0, portee: 28.0,
        cout: r(1900.0, 0.0, 430.0, 170.0, 0.0, 35.0), entretien: [5.2, 0.0, 3.0], temps: 95.0,
        batiment: "aeroport", tech: "mil_bombardiers", furtif: false, puissance: 17.0, produit: "" },
    UniteDef { id: "b2", nom: "B-2 Spirit", icone: "plane", domaine: DOM_AIR,
        desc: "Aile volante furtive : passe au travers des radars. Hors de prix.",
        att_sol: 115.0, att_air: 0.0, att_mer: 30.0, defense: 24.0, pv: 220.0, vitesse: 26.0, portee: 32.0,
        cout: r(3400.0, 0.0, 560.0, 260.0, 0.0, 110.0), entretien: [7.0, 0.0, 2.6], temps: 140.0,
        batiment: "aeroport", tech: "mil_bombardiers", furtif: true, puissance: 26.0, produit: "" },
    UniteDef { id: "bradley", nom: "M2 Bradley", icone: "truck-field", domaine: DOM_TERRE,
        desc: "Blindé américain : transporte l'infanterie et la couvre.",
        att_sol: 25.0, att_air: 6.0, att_mer: 0.0, defense: 21.0, pv: 175.0, vitesse: 6.0, portee: 0.0,
        cout: r(210.0, 0.0, 65.0, 15.0, 0.0, 0.0), entretien: [1.0, 0.0, 0.4], temps: 24.0,
        batiment: "usine_blindes", tech: "mil_blindes", furtif: false, puissance: 3.3, produit: "" },
    UniteDef { id: "vbci", nom: "VBCI", icone: "truck-field", domaine: DOM_TERRE,
        desc: "Blindé français à huit roues : rapide et solide.",
        att_sol: 19.0, att_air: 4.0, att_mer: 0.0, defense: 26.0, pv: 180.0, vitesse: 7.5, portee: 0.0,
        cout: r(195.0, 0.0, 60.0, 14.0, 0.0, 0.0), entretien: [0.9, 0.0, 0.3], temps: 22.0,
        batiment: "usine_blindes", tech: "mil_blindes", furtif: false, puissance: 3.1, produit: "" },
    UniteDef { id: "t90", nom: "T-90M", icone: "tank", domaine: DOM_TERRE,
        desc: "Char russe : simple, nombreux, efficace.",
        att_sol: 45.0, att_air: 2.0, att_mer: 0.0, defense: 33.0, pv: 280.0, vitesse: 4.4, portee: 0.0,
        cout: r(320.0, 0.0, 110.0, 24.0, 0.0, 0.0), entretien: [1.7, 0.0, 0.8], temps: 34.0,
        batiment: "usine_blindes", tech: "mil_blindes_lourds", furtif: false, puissance: 6.2, produit: "" },
    UniteDef { id: "leopard2", nom: "Leopard 2A7", icone: "tank", domaine: DOM_TERRE,
        desc: "Char allemand : l'équilibre parfait entre feu et blindage.",
        att_sol: 52.0, att_air: 2.0, att_mer: 0.0, defense: 41.0, pv: 320.0, vitesse: 4.6, portee: 0.0,
        cout: r(470.0, 0.0, 150.0, 38.0, 0.0, 5.0), entretien: [2.2, 0.0, 1.1], temps: 42.0,
        batiment: "usine_blindes", tech: "mil_blindes_lourds", furtif: false, puissance: 8.2, produit: "" },
    UniteDef { id: "leclerc", nom: "Leclerc XLR", icone: "tank", domaine: DOM_TERRE,
        desc: "Char français : le plus mobile, tire en roulant.",
        att_sol: 51.0, att_air: 3.0, att_mer: 0.0, defense: 37.0, pv: 290.0, vitesse: 5.4, portee: 0.0,
        cout: r(440.0, 0.0, 140.0, 34.0, 0.0, 6.0), entretien: [2.0, 0.0, 0.9], temps: 40.0,
        batiment: "usine_blindes", tech: "mil_blindes_lourds", furtif: false, puissance: 7.8, produit: "" },
    UniteDef { id: "abrams", nom: "M1A2 Abrams", icone: "tank", domaine: DOM_TERRE,
        desc: "Char américain : très puissant, très gourmand.",
        att_sol: 55.0, att_air: 2.0, att_mer: 0.0, defense: 45.0, pv: 340.0, vitesse: 4.0, portee: 0.0,
        cout: r(540.0, 0.0, 170.0, 42.0, 0.0, 8.0), entretien: [2.8, 0.0, 1.6], temps: 46.0,
        batiment: "usine_blindes", tech: "mil_blindes_lourds", furtif: false, puissance: 9.0, produit: "" },
    UniteDef { id: "merkava", nom: "Merkava Mk 4", icone: "tank", domaine: DOM_TERRE,
        desc: "Char israélien : son équipage passe avant tout, idéal en défense.",
        att_sol: 42.0, att_air: 3.0, att_mer: 0.0, defense: 54.0, pv: 350.0, vitesse: 3.8, portee: 0.0,
        cout: r(480.0, 0.0, 165.0, 36.0, 0.0, 5.0), entretien: [2.1, 0.0, 1.0], temps: 44.0,
        batiment: "usine_blindes", tech: "mil_blindes_lourds", furtif: false, puissance: 8.0, produit: "" },
    UniteDef { id: "t14", nom: "T-14 Armata", icone: "tank", domaine: DOM_TERRE,
        desc: "Tourelle sans équipage : le char de demain, au prix de demain.",
        att_sol: 66.0, att_air: 4.0, att_mer: 0.0, defense: 56.0, pv: 380.0, vitesse: 5.0, portee: 0.0,
        cout: r(980.0, 0.0, 260.0, 80.0, 0.0, 22.0), entretien: [3.4, 0.0, 1.4], temps: 75.0,
        batiment: "usine_blindes", tech: "mil_hypersonique", furtif: false, puissance: 13.0, produit: "" },
    UniteDef { id: "caesar", nom: "CAESAR", icone: "bomb", domaine: DOM_TERRE,
        desc: "Canon français sur camion : tire six obus et disparaît.",
        att_sol: 46.0, att_air: 0.0, att_mer: 10.0, defense: 5.0, pv: 85.0, vitesse: 5.0, portee: 3.0,
        cout: r(310.0, 0.0, 95.0, 16.0, 0.0, 3.0), entretien: [1.2, 0.0, 0.4], temps: 30.0,
        batiment: "usine_blindes", tech: "mil_artillerie", furtif: false, puissance: 4.6, produit: "" },
    UniteDef { id: "m109", nom: "M109 Paladin", icone: "bomb", domaine: DOM_TERRE,
        desc: "Obusier blindé américain, robuste.",
        att_sol: 41.0, att_air: 0.0, att_mer: 8.0, defense: 10.0, pv: 115.0, vitesse: 3.0, portee: 2.0,
        cout: r(270.0, 0.0, 95.0, 14.0, 0.0, 0.0), entretien: [1.1, 0.0, 0.4], temps: 28.0,
        batiment: "usine_blindes", tech: "mil_artillerie", furtif: false, puissance: 4.1, produit: "" },
    UniteDef { id: "pzh2000", nom: "PzH 2000", icone: "bomb", domaine: DOM_TERRE,
        desc: "Obusier allemand : la cadence de tir la plus élevée.",
        att_sol: 54.0, att_air: 0.0, att_mer: 10.0, defense: 11.0, pv: 125.0, vitesse: 3.0, portee: 3.0,
        cout: r(430.0, 0.0, 130.0, 24.0, 0.0, 5.0), entretien: [1.5, 0.0, 0.5], temps: 38.0,
        batiment: "usine_blindes", tech: "mil_artillerie", furtif: false, puissance: 5.8, produit: "" },
    UniteDef { id: "gepard", nom: "Gepard", icone: "crosshairs", domaine: DOM_TERRE,
        desc: "Double canon allemand contre les drones et hélicoptères.",
        att_sol: 10.0, att_air: 42.0, att_mer: 0.0, defense: 16.0, pv: 140.0, vitesse: 4.0, portee: 0.0,
        cout: r(240.0, 0.0, 80.0, 14.0, 0.0, 5.0), entretien: [1.0, 0.0, 0.3], temps: 25.0,
        batiment: "usine_blindes", tech: "mil_dca", furtif: false, puissance: 3.0, produit: "" },
    UniteDef { id: "pantsir", nom: "Pantsir-S1", icone: "crosshairs", domaine: DOM_TERRE,
        desc: "Canons et missiles russes sur le même camion.",
        att_sol: 8.0, att_air: 54.0, att_mer: 0.0, defense: 12.0, pv: 130.0, vitesse: 5.0, portee: 0.0,
        cout: r(320.0, 0.0, 95.0, 20.0, 0.0, 9.0), entretien: [1.2, 0.0, 0.3], temps: 30.0,
        batiment: "usine_blindes", tech: "mil_dca", furtif: false, puissance: 3.8, produit: "" },
    UniteDef { id: "fremm", nom: "Frégate FREMM", icone: "ship", domaine: DOM_MER,
        desc: "Frégate franco-italienne : chasse les sous-marins, protège les convois.",
        att_sol: 16.0, att_air: 30.0, att_mer: 34.0, defense: 27.0, pv: 350.0, vitesse: 5.5, portee: 0.0,
        cout: r(720.0, 0.0, 270.0, 55.0, 0.0, 8.0), entretien: [2.6, 0.0, 1.0], temps: 52.0,
        batiment: "port", tech: "mil_marine", furtif: false, puissance: 8.6, produit: "" },
    UniteDef { id: "arleigh_burke", nom: "Arleigh Burke", icone: "ship", domaine: DOM_MER,
        desc: "Destroyer américain bardé de missiles.",
        att_sol: 42.0, att_air: 34.0, att_mer: 50.0, defense: 37.0, pv: 560.0, vitesse: 5.8, portee: 2.0,
        cout: r(1300.0, 0.0, 520.0, 100.0, 0.0, 20.0), entretien: [4.0, 0.0, 1.8], temps: 85.0,
        batiment: "port", tech: "mil_marine_lourde", furtif: false, puissance: 15.5, produit: "" },
    UniteDef { id: "type055", nom: "Type 055", icone: "ship", domaine: DOM_MER,
        desc: "Le plus grand destroyer moderne, chinois.",
        att_sol: 46.0, att_air: 38.0, att_mer: 58.0, defense: 38.0, pv: 600.0, vitesse: 5.6, portee: 2.0,
        cout: r(1500.0, 0.0, 580.0, 115.0, 0.0, 24.0), entretien: [4.4, 0.0, 2.0], temps: 95.0,
        batiment: "port", tech: "mil_marine_lourde", furtif: false, puissance: 17.5, produit: "" },
    UniteDef { id: "suffren", nom: "Suffren", icone: "water", domaine: DOM_MER,
        desc: "Sous-marin nucléaire d'attaque français, d'un silence total.",
        att_sol: 14.0, att_air: 0.0, att_mer: 66.0, defense: 24.0, pv: 310.0, vitesse: 5.0, portee: 0.0,
        cout: r(980.0, 0.0, 360.0, 55.0, 0.0, 26.0), entretien: [3.0, 0.0, 0.7], temps: 70.0,
        batiment: "port", tech: "mil_marine_lourde", furtif: true, puissance: 11.5, produit: "" },
    UniteDef { id: "virginia", nom: "Classe Virginia", icone: "water", domaine: DOM_MER,
        desc: "Sous-marin nucléaire d'attaque américain.",
        att_sol: 20.0, att_air: 0.0, att_mer: 72.0, defense: 25.0, pv: 340.0, vitesse: 5.2, portee: 0.0,
        cout: r(1200.0, 0.0, 420.0, 70.0, 0.0, 32.0), entretien: [3.5, 0.0, 0.9], temps: 82.0,
        batiment: "port", tech: "mil_marine_lourde", furtif: true, puissance: 13.6, produit: "" },
    UniteDef { id: "charles_de_gaulle", nom: "Charles de Gaulle", icone: "anchor", domaine: DOM_MER,
        desc: "Porte-avions nucléaire français.",
        att_sol: 46.0, att_air: 48.0, att_mer: 34.0, defense: 47.0, pv: 1150.0, vitesse: 4.6, portee: 3.0,
        cout: r(2900.0, 0.0, 1000.0, 240.0, 0.0, 70.0), entretien: [8.8, 0.0, 3.2], temps: 170.0,
        batiment: "port", tech: "mil_porte_avions", furtif: false, puissance: 34.0, produit: "" },
    UniteDef { id: "gerald_ford", nom: "Gerald R. Ford", icone: "anchor", domaine: DOM_MER,
        desc: "Le plus grand navire de guerre jamais construit.",
        att_sol: 62.0, att_air: 66.0, att_mer: 40.0, defense: 62.0, pv: 1700.0, vitesse: 4.6, portee: 4.0,
        cout: r(5200.0, 0.0, 1700.0, 420.0, 0.0, 130.0), entretien: [14.0, 0.0, 4.8], temps: 280.0,
        batiment: "port", tech: "mil_porte_avions", furtif: false, puissance: 58.0, produit: "" },
];

/// Modele reel -> unite generique dont il partage l'equipage et les emplois
/// (porteur de missiles, navire a couler...).
pub const FAMILLES: &[(&str, &str)] = &[
    ("f16", "chasseur"),
    ("a10", "chasseur"),
    ("su35", "chasseur"),
    ("rafale", "chasseur"),
    ("eurofighter", "chasseur"),
    ("f35", "chasseur_furtif"),
    ("su57", "chasseur_furtif"),
    ("j20", "chasseur_furtif"),
    ("apache", "helicoptere"),
    ("ka52", "helicoptere"),
    ("tb2", "drone"),
    ("reaper", "drone"),
    ("b52", "bombardier"),
    ("tu160", "bombardier"),
    ("b2", "bombardier"),
    ("bradley", "blinde_leger"),
    ("vbci", "blinde_leger"),
    ("t90", "char"),
    ("leopard2", "char"),
    ("leclerc", "char"),
    ("abrams", "char"),
    ("merkava", "char"),
    ("t14", "char"),
    ("caesar", "artillerie"),
    ("m109", "artillerie"),
    ("pzh2000", "artillerie"),
    ("gepard", "dca_mobile"),
    ("pantsir", "dca_mobile"),
    ("fremm", "fregate"),
    ("arleigh_burke", "destroyer"),
    ("type055", "destroyer"),
    ("suffren", "sous_marin"),
    ("virginia", "sous_marin"),
    ("charles_de_gaulle", "porte_avions"),
    ("gerald_ford", "porte_avions"),
];

pub fn famille(id: &str) -> &str {
    FAMILLES.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or(id)
}

pub fn unite(id: &str) -> Option<&'static UniteDef> {
    UNITES.iter().find(|u| u.id == id)
}

// ── Technologies ──────────────────────────────────────────────────
#[derive(Serialize)]
pub struct TechDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub branche: &'static str,
    pub icone: &'static str,
    pub desc: &'static str,
    pub cout: f64,
    pub prereq: &'static [&'static str],
    /// Rang dans la branche (colonne d'affichage de l'arbre).
    pub rang: u8,
}

pub const BRANCHES: [(&str, &str, &str, &str); 5] = [
    ("militaire", "Militaire", "shield-halved", "#dc2626"),
    ("economie", "Économie", "chart-line", "#f59e0b"),
    ("societe", "Société", "people-roof", "#8b5cf6"),
    ("diplomatie", "Diplomatie", "handshake", "#3b82f6"),
    ("industrie", "Industrie", "industry", "#4fa553"),
];

pub const TECHS: &[TechDef] = &[
    // ── Nouvelles recherches (TVA, population, armee unique) ──
    TechDef { id: "mil_conscription", nom: "Conscription", branche: "militaire", icone: "person-military-rifle", rang: 1,
        desc: "Service militaire organisé : les recrues sont formées 40 % plus vite.", cout: 120.0, prereq: &[] },
    TechDef { id: "mil_ecoles", nom: "Écoles d'équipage", branche: "militaire", icone: "user-graduate", rang: 3,
        desc: "Des équipages mieux formés : le matériel demande 30 % de soldats en moins.", cout: 320.0, prereq: &["mil_blindes"] },
    TechDef { id: "eco_fiscalite", nom: "Administration fiscale", branche: "economie", icone: "receipt", rang: 1,
        desc: "La TVA est mieux collectée : +10 % d'activité taxable.", cout: 130.0, prereq: &[] },
    TechDef { id: "eco_distribution", nom: "Grande distribution", branche: "economie", icone: "cart-shopping", rang: 3,
        desc: "Les centres commerciaux rapportent 50 % de plus.", cout: 300.0, prereq: &["eco_commerce"] },
    TechDef { id: "soc_vaccination", nom: "Vaccination", branche: "societe", icone: "syringe", rang: 3,
        desc: "Campagnes de vaccination : 15 % de décès en moins.", cout: 260.0, prereq: &["eco_sante"] },
    TechDef { id: "soc_famille", nom: "Politique familiale", branche: "societe", icone: "baby-carriage", rang: 3,
        desc: "Crèches et allocations : la prime de natalité fait 30 % plus d'effet.", cout: 240.0, prereq: &["eco_sante"] },
    TechDef { id: "soc_police", nom: "Police scientifique", branche: "societe", icone: "fingerprint", rang: 2,
        desc: "Les commissariats sont 50 % plus efficaces contre les révoltes.", cout: 200.0, prereq: &[] },
    TechDef { id: "soc_integration", nom: "Intégration", branche: "societe", icone: "hands-holding-child", rang: 4,
        desc: "Écoles et services pour tous : 40 % de révoltes en moins, les provinces adoptent votre religion 30 % plus vite.", cout: 380.0, prereq: &["soc_police"] },
    TechDef { id: "ind_robotisation", nom: "Robotisation", branche: "industrie", icone: "robot", rang: 4,
        desc: "Des robots dans les usines : chaque bâtiment demande 20 % d'ouvriers en moins.", cout: 420.0, prereq: &["ind_electronique"] },
    // ── Militaire ──
    TechDef { id: "mil_blindes", nom: "Mécanisation", branche: "militaire", icone: "truck-field", rang: 2,
        desc: "Débloque l'usine de blindés et le véhicule blindé.", cout: 160.0, prereq: &["mil_conscription"] },
    TechDef { id: "mil_marine", nom: "Marine de guerre", branche: "militaire", icone: "anchor", rang: 2,
        desc: "Débloque le chantier naval et la frégate.", cout: 180.0, prereq: &[] },
    TechDef { id: "mil_artillerie", nom: "Artillerie moderne", branche: "militaire", icone: "bomb", rang: 3,
        desc: "Débloque l'artillerie à longue portée.", cout: 260.0, prereq: &["mil_blindes"] },
    TechDef { id: "mil_blindes_lourds", nom: "Chars de combat", branche: "militaire", icone: "tank", rang: 3,
        desc: "Débloque le char de combat principal.", cout: 340.0, prereq: &["mil_blindes"] },
    TechDef { id: "mil_aviation", nom: "Aviation militaire", branche: "militaire", icone: "jet-fighter", rang: 3,
        desc: "Débloque la base aérienne, le chasseur et l'hélicoptère.", cout: 380.0, prereq: &["mil_conscription"] },
    TechDef { id: "mil_amphibie", nom: "Opérations amphibies", branche: "militaire", icone: "water", rang: 3,
        desc: "Les troupes terrestres peuvent traverser la mer (à vitesse réduite) si vous possédez un chantier naval.", cout: 300.0, prereq: &["mil_marine"] },
    TechDef { id: "mil_marine_lourde", nom: "Flotte de haute mer", branche: "militaire", icone: "ship", rang: 4,
        desc: "Débloque le destroyer et le sous-marin.", cout: 520.0, prereq: &["mil_marine"] },
    TechDef { id: "mil_bombardiers", nom: "Bombardement stratégique", branche: "militaire", icone: "plane", rang: 4,
        desc: "Débloque le bombardier lourd.", cout: 560.0, prereq: &["mil_aviation"] },
    TechDef { id: "mil_dca", nom: "Défense antiaérienne", branche: "militaire", icone: "crosshairs", rang: 4,
        desc: "Débloque la batterie sol-air et la DCA mobile.", cout: 420.0, prereq: &["mil_aviation"] },
    TechDef { id: "mil_forces_speciales", nom: "Forces spéciales", branche: "militaire", icone: "user-secret", rang: 4,
        desc: "Débloque les forces spéciales furtives.", cout: 450.0, prereq: &["mil_conscription"] },
    TechDef { id: "mil_radar", nom: "Détection radar", branche: "militaire", icone: "satellite-dish", rang: 4,
        desc: "Débloque la station radar (vision étendue, détection des furtifs).", cout: 400.0, prereq: &["mil_aviation"] },
    TechDef { id: "mil_drones", nom: "Drones armés", branche: "militaire", icone: "plane-up", rang: 5,
        desc: "Débloque le drone armé.", cout: 620.0, prereq: &["mil_bombardiers"] },
    TechDef { id: "mil_porte_avions", nom: "Groupe aéronaval", branche: "militaire", icone: "anchor", rang: 5,
        desc: "Débloque le porte-avions.", cout: 900.0, prereq: &["mil_marine_lourde", "mil_aviation"] },
    TechDef { id: "mil_missiles", nom: "Missiles de croisière", branche: "militaire", icone: "rocket", rang: 5,
        desc: "Débloque le silo à missiles et le missile de croisière.", cout: 800.0, prereq: &["mil_artillerie"] },
    TechDef { id: "mil_bouclier", nom: "Bouclier antimissile", branche: "militaire", icone: "shield-halved", rang: 6,
        desc: "Les batteries sol-air peuvent intercepter tous les missiles, y compris nucléaires.", cout: 1100.0, prereq: &["mil_missiles", "mil_radar"] },
    TechDef { id: "mil_balistique", nom: "Missiles balistiques", branche: "militaire", icone: "rocket", rang: 6,
        desc: "Débloque le missile balistique à longue portée.", cout: 1200.0, prereq: &["mil_missiles"] },
    TechDef { id: "mil_hypersonique", nom: "Armes hypersoniques", branche: "militaire", icone: "meteor", rang: 7,
        desc: "Kinjal, Zircon, DF-17 et Avangard : plus de 5 fois la vitesse du son, presque impossibles à intercepter.", cout: 1600.0, prereq: &["mil_balistique", "mil_radar"] },
    TechDef { id: "mil_nucleaire", nom: "Dissuasion nucléaire", branche: "militaire", icone: "radiation", rang: 7,
        desc: "Le projet final : débloque l'arme nucléaire et les armes ultimes (antimatière, trou noir, point zéro). Exige TOUTES les autres technologies, puis au moins 14 jours de recherche. Son emploi ruine votre réputation.", cout: 1000000.0, prereq: &["mil_balistique", "ind_nucleaire_civil"] },

    // ── Economie ──
    TechDef { id: "eco_commerce", nom: "Commerce international", branche: "economie", icone: "scale-balanced", rang: 2,
        desc: "Frais du marché mondial divisés par deux.", cout: 160.0, prereq: &["eco_fiscalite"] },
    TechDef { id: "eco_banque", nom: "Système bancaire", branche: "economie", icone: "building-columns", rang: 3,
        desc: "Banques et marchés financiers : +8 % de crédits.", cout: 260.0, prereq: &["eco_fiscalite"] },
    TechDef { id: "eco_sante", nom: "Santé publique", branche: "societe", icone: "hospital", rang: 2,
        desc: "Débloque l'hôpital.", cout: 240.0, prereq: &[] },
    TechDef { id: "eco_energies", nom: "Énergies renouvelables", branche: "economie", icone: "solar-panel", rang: 4,
        desc: "Débloque le parc solaire.", cout: 340.0, prereq: &["eco_commerce"] },
    TechDef { id: "eco_mondialisation", nom: "Mondialisation", branche: "economie", icone: "globe", rang: 5,
        desc: "+20 % sur les ventes au marché mondial, frais nuls.", cout: 800.0, prereq: &["eco_commerce", "eco_banque"] },
    TechDef { id: "eco_etat_providence", nom: "État-providence", branche: "societe", icone: "people-group", rang: 5,
        desc: "+20 % de croissance démographique et +10 % d'impôts.", cout: 700.0, prereq: &["soc_famille", "soc_vaccination"] },

    // ── Diplomatie ──
    TechDef { id: "dip_ambassades", nom: "Réseau d'ambassades", branche: "diplomatie", icone: "handshake", rang: 2,
        desc: "Débloque l'ambassade.", cout: 150.0, prereq: &[] },
    TechDef { id: "dip_alliances", nom: "Traités d'alliance", branche: "diplomatie", icone: "flag", rang: 2,
        desc: "Permet de fonder un bloc d'alliance.", cout: 180.0, prereq: &[] },
    TechDef { id: "dip_renseignement", nom: "Renseignement", branche: "diplomatie", icone: "binoculars", rang: 3,
        desc: "+1 de vision et composition exacte des armées étrangères visibles.", cout: 260.0, prereq: &["dip_ambassades"] },
    TechDef { id: "dip_traites", nom: "Droit international", branche: "diplomatie", icone: "scale-balanced", rang: 3,
        desc: "Pactes de non-agression doublés en durée, +0,15 influence/min.", cout: 280.0, prereq: &["dip_alliances"] },
    TechDef { id: "dip_espionnage", nom: "Services secrets", branche: "diplomatie", icone: "user-secret", rang: 4,
        desc: "Débloque les opérations d'espionnage : sabotage, vol technologique, déstabilisation.", cout: 480.0, prereq: &["dip_renseignement"] },
    TechDef { id: "dip_onu", nom: "Siège international", branche: "diplomatie", icone: "building-un", rang: 5,
        desc: "+400 troupes maximum et +0,5 influence/min.", cout: 900.0, prereq: &["dip_traites", "dip_ambassades"] },

    // ── Industrie ──
    TechDef { id: "ind_extraction", nom: "Extraction avancée", branche: "industrie", icone: "oil-well", rang: 2,
        desc: "+25 % de minerais.", cout: 190.0, prereq: &[] },
    TechDef { id: "ind_electronique", nom: "Électronique", branche: "industrie", icone: "microchip", rang: 3,
        desc: "+10 % de recherche, débloque l'extracteur de terres rares.", cout: 300.0, prereq: &["ind_extraction"] },
    TechDef { id: "ind_nucleaire_civil", nom: "Nucléaire civil", branche: "industrie", icone: "atom", rang: 4,
        desc: "Centrales nucléaires sûres : plus aucun risque d'accident à leur mise en service.", cout: 600.0, prereq: &["ind_electronique"] },
    TechDef { id: "ind_spatial", nom: "Programme spatial", branche: "industrie", icone: "satellite", rang: 5,
        desc: "Débloque le centre spatial et ses satellites : voir un pays entier, mieux guider ses missiles, être prévenu des tirs.", cout: 850.0, prereq: &["ind_electronique", "mil_radar"] },
    TechDef { id: "ind_grands_travaux", nom: "Grands travaux", branche: "industrie", icone: "helmet-safety", rang: 5,
        desc: "Niveau maximal des bâtiments porté de 5 à 8.", cout: 750.0, prereq: &["ind_robotisation"] },
];

pub fn tech(id: &str) -> Option<&'static TechDef> {
    TECHS.iter().find(|t| t.id == id)
}

// ── Ameliorations : bonus a niveaux, sans prerequis ─────────────────
// Recherchees comme les technologies (identifiant « am:<id> ») ; chaque
// niveau coute `cout * 1.5^niveau_actuel` points.
#[derive(Serialize)]
pub struct AmelioDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub branche: &'static str,
    pub icone: &'static str,
    /// Effet d'UN niveau.
    pub desc: &'static str,
    pub cout: f64,
    pub max: u8,
}

pub const AMELIORATIONS: &[AmelioDef] = &[
    AmelioDef { id: "armement", nom: "Armement", branche: "militaire", icone: "crosshairs", desc: "+5 % d'attaque des unités terrestres", cout: 60.0, max: 10 },
    AmelioDef { id: "robotique", nom: "Chaînes de production", branche: "militaire", icone: "screwdriver-wrench", desc: "+7 % de vitesse de production des unités", cout: 80.0, max: 10 },
    AmelioDef { id: "logistique", nom: "Logistique", branche: "militaire", icone: "truck", desc: "-4 % d'entretien des unités", cout: 70.0, max: 10 },
    AmelioDef { id: "fiscalite", nom: "Fiscalité", branche: "economie", icone: "coins", desc: "+5 % de crédits", cout: 60.0, max: 10 },
    AmelioDef { id: "agronomie", nom: "Agronomie", branche: "economie", icone: "wheat-awn", desc: "+5 % de population maximale", cout: 50.0, max: 10 },
    AmelioDef { id: "urbanisme", nom: "Urbanisme", branche: "economie", icone: "city", desc: "+6 % de population dans les villes", cout: 70.0, max: 10 },
    AmelioDef { id: "administration", nom: "Administration", branche: "diplomatie", icone: "map-location-dot", desc: "+80 troupes maximum par niveau", cout: 60.0, max: 10 },
    AmelioDef { id: "rayonnement", nom: "Rayonnement", branche: "diplomatie", icone: "bullhorn", desc: "+6 % d'influence, annexions 5 % moins chères", cout: 70.0, max: 10 },
    AmelioDef { id: "productivite", nom: "Productivité", branche: "industrie", icone: "gears", desc: "+6 % de vitesse de construction", cout: 60.0, max: 10 },
    AmelioDef { id: "siderurgie", nom: "Sidérurgie", branche: "industrie", icone: "fire-flame-curved", desc: "-3 % de métal sur tous les coûts", cout: 70.0, max: 10 },
    AmelioDef { id: "stockage", nom: "Stockage", branche: "industrie", icone: "warehouse", desc: "+12 % de capacité de stockage", cout: 50.0, max: 10 },
    AmelioDef { id: "sciences", nom: "Sciences", branche: "industrie", icone: "microscope", desc: "+8 % de recherche", cout: 80.0, max: 10 },
];

/// Cout reel d'une technologie, selon son rang : la premiere tombe en
/// quelques minutes, la derniere avant l'arme nucleaire en plusieurs
/// heures. L'arbre entier demande deux a trois semaines.
pub const COEF_RANG: [f64; 8] = [1.0, 1.0, 3.0, 10.0, 40.0, 110.0, 260.0, 400.0];
pub fn cout_tech(d: &TechDef) -> f64 {
    if d.id == crate::jeu::TECH_FINALE { d.cout } else { (d.cout * COEF_RANG[(d.rang as usize).min(7)]).round() }
}
/// Cout du niveau suivant d'une amelioration deja au niveau `n`.
pub fn cout_amelio(d: &AmelioDef, n: f64) -> f64 {
    (d.cout * 8.0 * 1.6f64.powf(n)).round()
}

pub fn amelioration(id: &str) -> Option<&'static AmelioDef> {
    AMELIORATIONS.iter().find(|a| a.id == id)
}

// ── Specialisations nationales ────────────────────────────────────
#[derive(Serialize)]
pub struct SpeDef {
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: &'static str,
    pub desc: &'static str,
}

pub const SPECIALISATIONS: &[SpeDef] = &[
    SpeDef { id: "industrielle", nom: "Puissance industrielle", icone: "industry",
        desc: "+15 % de vitesse de construction, -10 % de métal sur les coûts." },
    SpeDef { id: "commerciale", nom: "Nation marchande", icone: "coins",
        desc: "+15 % de crédits, frais du marché divisés par deux." },
    SpeDef { id: "militaire", nom: "Tradition militaire", icone: "shield-halved",
        desc: "+10 % d'attaque, -15 % de coût des unités." },
    SpeDef { id: "diplomatique", nom: "Vocation diplomatique", icone: "handshake",
        desc: "+30 % d'influence, +160 troupes maximum." },
    SpeDef { id: "scientifique", nom: "Élite scientifique", icone: "flask",
        desc: "+20 % de recherche, laboratoires deux fois plus inventifs, plans 20 % moins chers au marché." },
    SpeDef { id: "agricole", nom: "Grenier du monde", icone: "wheat-awn",
        desc: "+40 % de croissance démographique." },
    SpeDef { id: "miniere", nom: "Nation minière", icone: "helmet-safety",
        desc: "+20 % de tous les minerais." },
    SpeDef { id: "energetique", nom: "Puissance énergétique", icone: "bolt",
        desc: "+30 % d'électricité produite, centrales thermiques 25 % plus sobres." },
    SpeDef { id: "batisseuse", nom: "Empire bâtisseur", icone: "map-location-dot",
        desc: "Expansion en terres neutres 25 % moins coûteuse en troupes, +120 troupes maximum." },
    SpeDef { id: "forteresse", nom: "Nation forteresse", icone: "chess-rook",
        desc: "+25 % de défense dans vos provinces, fortifications 30 % moins chères." },
];

pub fn specialisation(id: &str) -> Option<&'static SpeDef> {
    SPECIALISATIONS.iter().find(|s| s.id == id)
}

/// Palette proposee a la creation d'un pays (le client peut aussi
/// envoyer n'importe quelle couleur #rrggbb).
pub const COULEURS_PAYS: &[&str] = &[
    "#e53935", "#1e88e5", "#43a047", "#fdd835", "#8e24aa", "#fb8c00", "#00acc1", "#d81b60",
    "#6d4c41", "#3949ab", "#7cb342", "#f4511e", "#5e35b1", "#00897b", "#c0ca33", "#546e7a",
];

/// Emblemes proposes (icones du jeu d'icones VEX).
pub const EMBLEMES: &[&str] = &[
    "star", "crown", "shield-halved", "dove", "sun", "moon", "fire-flame-curved", "bolt",
    "anchor", "tree", "mountain", "feather", "chess-knight", "chess-rook", "dragon", "crow",
    "globe", "gem", "leaf", "snowflake", "skull", "hammer", "wheat-awn", "atom",
];
