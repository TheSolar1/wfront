// Fichier fabrique par outils/langue/fabriquer.js : ne pas modifier a la main.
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
  { nom: 'Build', ico: 'hammer', ouvre: '',
    but: 'Build two buildings', aide: 'Left-click one of your tiles, then “Build”. A mine or a quarry gives ore, a power plant gives electricity, an oil well gives credits.' },
  { nom: 'Research', ico: 'flask', ouvre: 'The <b>Research</b> menu and the laboratory. Each technology gives a bonus, a building or equipment. Pick one: research goes on even while you are away.',
    but: 'Finish one technology', aide: 'Open the “Research” menu and choose an available technology. A laboratory speeds up research.', cible: 'recherche' },
  { nom: 'Your troops', ico: 'person-military-rifle', ouvre: 'Your <b>troop reserve</b> (at the bottom of the map) and the <b>barracks</b>. Right-click free land next to you: part of your troops will take it. The <b>Rankings</b> show where you stand among the other countries.',
    but: 'Build a barracks', aide: 'Left-click one of your tiles, “Build”, then “Military”. The barracks trains your people into soldiers on its own.', cible: 'classement' },
  { nom: 'Industry and the market', ico: 'industry', ouvre: 'The <b>Market</b> to buy and sell ore, and the <b>Factories</b> to make products that give bonuses.',
    but: 'Build an industrial complex', aide: 'Left-click one of your tiles, “Build”, then “Industry”. It makes everything you order in the “Factories” menu.', cible: 'marche' },
  { nom: 'The other countries', ico: 'handshake', ouvre: '<b>Diplomacy</b> and <b>Alliances</b>: pacts, trade, aid… or war. Click a country to deal with it. <b>Messages</b> to chat, <b>The Front</b> to read the world newspaper.',
    but: 'Discover four technologies', aide: 'The queue runs your research one after the other. Meanwhile, offer a trade agreement to a neighbor: it pays both countries.', cible: 'diplomatie' },
  { nom: 'Governing', ico: 'chess', ouvre: 'The <b>Strategy</b> menu (policies, ambition, decisions, daily missions) and the <b>Population</b> menu (recruitment, religions). <b>My country</b> now shows public opinion and VAT.',
    but: 'Choose a policy or an ambition', aide: '“Strategy” menu. Each policy has a benefit and a price; the ambition gives permanent bonuses.', cible: 'strategie' },
  { nom: 'The modern army', ico: 'jet-fighter', ouvre: 'The <b>Army</b> menu: tanks, aircraft, ships, generals and defense. Military buildings arrive with their technologies.',
    but: 'Discover ten technologies', aide: 'The military branch opens armor, aviation and the navy. Think about defending yourself too: fortifications and surface-to-air batteries.', cible: 'armee' },
  { nom: 'Great power', ico: 'rocket', ouvre: 'Everything else: <b>uranium</b>, nuclear power, missiles, satellites, great projects. You now see the whole game. The <b>Guide</b> explains every rule.' },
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
