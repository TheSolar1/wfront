// ══════════════════════════════════════════════════════════════════
// etapes.js — Le jeu se dévoile petit à petit (voir src/etapes.rs)
//
// Une nouvelle nation ne voit que l'essentiel. Chaque étape a un objectif ;
// l'atteindre (ou laisser passer un peu de temps) ouvre la suivante, avec
// une courte explication. Le serveur tient le numéro de l'étape ; ici, on
// sait ce que chacune montre.
// ══════════════════════════════════════════════════════════════════

export const TOUT = 8;

export const ETAPES = [
  { nom: 'Bâtir', ico: 'hammer', ouvre: '',
    but: 'Construisez deux bâtiments', aide: 'Clic gauche sur une de vos cases, puis « Construire ». Une mine ou une carrière donne des minerais, une centrale de l\'électricité, un puits de pétrole des crédits.' },
  { nom: 'La recherche', ico: 'flask', ouvre: 'Le menu <b>Recherche</b> et le laboratoire. Chaque technologie donne un bonus, un bâtiment ou du matériel. Choisissez-en une : la recherche continue même quand vous êtes absent.',
    but: 'Terminez une technologie', aide: 'Ouvrez le menu « Recherche » et choisissez une technologie disponible. Un laboratoire accélère les recherches.', cible: 'recherche' },
  { nom: 'Vos troupes', ico: 'person-military-rifle', ouvre: 'Votre <b>réserve de troupes</b> (en bas de la carte) et la <b>caserne</b>. Clic droit sur une terre libre voisine : une part de vos troupes va s\'en emparer. Le <b>Classement</b> vous situe parmi les autres pays.',
    but: 'Construisez une caserne', aide: 'Clic gauche sur une de vos cases, « Construire », puis « Militaire ». La caserne forme vos habitants en soldats, toute seule.', cible: 'classement' },
  { nom: 'L\'industrie et le marché', ico: 'industry', ouvre: 'Le <b>Marché</b> pour acheter et vendre des minerais, et les <b>Usines</b> pour fabriquer des produits qui donnent des bonus.',
    but: 'Construisez un complexe industriel', aide: 'Clic gauche sur une de vos cases, « Construire », puis « Industrie ». Il fabrique tout ce que vous commandez dans le menu « Usines ».', cible: 'marche' },
  { nom: 'Les autres pays', ico: 'handshake', ouvre: 'La <b>Diplomatie</b> et les <b>Alliances</b> : pactes, commerce, aide… ou guerre. Cliquez sur un pays pour lui parler. <b>Messages</b> pour discuter, <b>Le Front</b> pour lire le journal du monde.',
    but: 'Découvrez quatre technologies', aide: 'La file d\'attente enchaîne les recherches. Pendant ce temps, proposez un accord commercial à un voisin : il rapporte aux deux pays.', cible: 'diplomatie' },
  { nom: 'Gouverner', ico: 'chess', ouvre: 'Le menu <b>Stratégie</b> (politiques, ambition, décisions, missions du jour) et le menu <b>Population</b> (recrutement, religions). <b>Mon pays</b> montre maintenant l\'opinion et la TVA.',
    but: 'Choisissez une politique ou une ambition', aide: 'Menu « Stratégie ». Chaque politique a un avantage et un prix ; l\'ambition donne des bonus permanents.', cible: 'strategie' },
  { nom: 'L\'armée moderne', ico: 'jet-fighter', ouvre: 'Le menu <b>Armée</b> : chars, avions, navires, généraux et défense. Les bâtiments militaires arrivent avec leurs technologies.',
    but: 'Découvrez dix technologies', aide: 'La branche militaire ouvre les blindés, l\'aviation et la marine. Pensez aussi à vous défendre : fortifications et batteries sol-air.', cible: 'armee' },
  { nom: 'Grande puissance', ico: 'rocket', ouvre: 'Tout le reste : <b>uranium</b>, énergie nucléaire, missiles, satellites, grands projets. Vous voyez maintenant le jeu entier. Le <b>Guide</b> explique chaque règle.' },
];

const MENUS = { recherche: 2, classement: 3, fabrication: 4, marche: 4, diplomatie: 5, blocs: 5, gazette: 5, chat: 5, strategie: 6, population: 6, armee: 7 };
/** Bâtiments sans technologie : l'étape qui les montre. Les autres se
 *  montrent quand leur technologie est acquise. */
const BATIMENTS = { laboratoire: 2, caserne: 3, raffinerie: 4, usine: 4, entrepot: 4, centre_commercial: 4, extracteur_tr: 4, commissariat: 6, fort: 7,
  mine_uranium: 8, foreuse: 8, centrale_nucleaire: 8, enrichissement: 8, centrale_fusion: 8, labo_quantique: 8 };
const RESSOURCES = { 5: 4, 4: 8, 3: 8 };
const BRANCHES = { militaire: 3, diplomatie: 5 };

/** Étape du joueur (tout est visible pour un observateur). */
export const etape = S => S.moi?.etape ?? TOUT;
export const complet = S => etape(S) >= TOUT;
const enGuerre = S => Object.values(S.relations || {}).some(r => r.etat === 'guerre');

/** Sans pays, on ne voit que ce qui se regarde. En guerre, l'armée et la diplomatie s'ouvrent tout de suite. */
export const voitMenu = (S, id) => !S.moi ? !['strategie', 'population', 'recherche', 'fabrication', 'armee', 'diplomatie', 'marche'].includes(id) : etape(S) >= (MENUS[id] || 1) || ((id === 'armee' || id === 'diplomatie') && enGuerre(S));
export const voitRes = (S, i) => etape(S) >= (RESSOURCES[i] || 1);
export const voitBranche = (S, id) => etape(S) >= (BRANCHES[id] || 1);
export function voitBat(S, d) {
  if (complet(S)) return true;
  if (d.tech) return S.moi.techs.includes(d.tech);
  return etape(S) >= (BATIMENTS[d.id] || 1);
}
/** Matériel : avant la fin, on cache ce qui demande une technologie absente. */
export const voitUnite = (S, u) => complet(S) || (!u.produit && (!u.tech || S.moi.techs.includes(u.tech)));
/** Bâtiments qui apparaissent à cette étape précise. */
export const nouveauxBatiments = (S, n) => S.defs.batiments.filter(d => d.constructible && !d.tech && (BATIMENTS[d.id] || 1) === n);
