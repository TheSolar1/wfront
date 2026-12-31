// Fichier fabrique par outils/langue/fabriquer.js : ne pas modifier a la main.
// ══════════════════════════════════════════════════════════════════
// strategie.js — Panneaux Strategie et Diplomatie
// Politiques, decisions, missions, ambition, medailles, conseiller ;
// accords commerciaux, embargos, Conseil mondial, guerres, grands projets.
// Comme panneaux.js : du HTML, et des boutons data-act lus par jeu.js.
// ══════════════════════════════════════════════════════════════════

import { ico, esc, fmt, duree, signe } from './util.js';
import { drapeau, titre, vide, barre, listeNations } from './panneaux.js';
import { autresBlocus, ligneBlocus } from './commandement.js';

export const NOMS_EF = {
  credits: 'Credits', minerais: 'Ores', vitesse: 'Construction', recherche: 'Research', influence: 'Influence', croissance: 'Birth rate',
  troupes: 'Maximum troops', attaque: 'Attack', defense: 'Defence', entretien: 'Army upkeep', commerce: 'Trade', opinion: 'Opinion',
};
const maintenant = () => Date.now() / 1000;

/** Etiquettes vertes ou rouges d'une liste d'effets [genre, valeur]. */
export function effets(liste) {
  return `<div class="wf-efs">${liste.map(([g, v]) => {
    const bon = g === 'entretien' ? v < 0 : v > 0;
    const n = g === 'opinion' ? Math.abs(v) : Math.round(Math.abs(v) * 1000) / 10 + ' %';
    return `<span class="wf-ef ${bon ? 'bon' : 'mal'}">${esc(NOMS_EF[g] || g)} ${v > 0 ? '+' : '−'}${String(n)}</span>`;
  }).join('')}</div>`;
}
const effetsTexte = l => `<div class="wf-efs">${l.map(([t, bon]) => `<span class="wf-ef ${bon ? 'bon' : 'mal'}">${esc(t)}</span>`).join('')}</div>`;

function onglets(S, cle, liste) {
  const actif = S[cle] || liste[0][0];
  return `<div class="wf-onglets">${liste.map(([id, nom, ic, n]) => `<button class="${id === actif ? 'actif' : ''}" data-act="onglet_strat" data-cle="${cle}" data-onglet="${id}">${ico(ic)} ${nom}${n ? ` <small>${n}</small>` : ''}</button>`).join('')}</div>`;
}

// ══════════════════════════════════════════════════════════════════
// Conseiller : ce qui merite votre attention, du plus urgent au moins
// ══════════════════════════════════════════════════════════════════
export function conseils(S) {
  const m = S.moi, b = m?.bilan;
  if (!m || !b) return [];
  const c = [];
  const st = m.strat || {}, ch = m.choix || {};
  const dit = (icone, t, texte, bouton, act, data = {}) => c.push({ icone, titre: t, texte, bouton, act, data });
  const guerres = Object.values(S.relations || {}).filter(r => r.etat === 'guerre').length;
  if (ch.decision) dit(ch.decision.icone, ch.decision.titre, 'A decision awaits you.', 'Decide', 'decision_voir');
  if (m.res[0] <= 0 && b.conso[0] > b.prod[0]) dit('triangle-exclamation', 'Empty treasury', 'You spend more than you earn: your soldiers will desert. Sell ore, cut upkeep or raise VAT a little.', 'Market', 'ouvrir', { panneau: 'marche' });
  if (guerres && m.troupes < b.troupes_max * 0.25) dit('person-military-rifle', 'Army weakened in the middle of a war', `${fmt(m.troupes)} soldiers out of ${fmt(b.troupes_max)}: recruit before attacking.`, 'Population', 'ouvrir', { panneau: 'population' });
  if (b.elec_ratio < 0.999) dit('bolt', 'Not enough electricity', `Your buildings are running at ${Math.round(b.elec_ratio * 100)} %. Build a thermal power plant or a solar farm.`, 'My country', 'ouvrir', { panneau: 'pays' });
  if (!m.recherche) dit('flask', 'No research in progress', `${fmt(m.recherche_stock)} points are waiting to be used.`, 'Research', 'ouvrir', { panneau: 'recherche' });
  if ((m.opinion ?? 60) < 42) dit('face-frown', 'The people are grumbling', 'Below 40, strikes begin. See what is weighing on opinion.', 'My country', 'ouvrir', { panneau: 'pays' });
  (st.missions || []).forEach((x, k) => { if (!x.recue && progresMission(m, x) >= 1) dit('gift', 'Mission accomplished', 'A reward awaits you.', 'Collect', 'mission_prime', { k }); });
  const r = S.diplo?.resolution;
  if (r && !r.votes[m.id]) dit('check-to-slot', 'The World Council is voting', `“${resDef(S, r.genre)?.nom || ''}”: your vote counts.`, 'Vote', 'ouvrir_onglet', { panneau: 'diplomatie', cle: 'ongletDiplo', onglet: 'conseil' });
  if (b.travail < 0.9) dit('users', 'Workers are missing', `Only ${Math.round(b.travail * 100)} % of jobs are filled: build cities, or lower VAT.`, 'Population', 'ouvrir', { panneau: 'population' });
  if (m.res[2] >= b.stock * 0.98) dit('warehouse', 'Warehouses full', 'Your mines are working for nothing. Sell ore or build a warehouse.', 'Market', 'ouvrir', { panneau: 'marche' });
  if ((st.politiques || []).length < (ch.emplacements || 1) && m.influence >= (S.defs.strategie?.cout_politique || 25)) dit('landmark', 'A policy slot is free', 'Set a course for the country.', 'Policies', 'ouvrir_onglet', { panneau: 'strategie', cle: 'ongletStrat', onglet: 'politiques' });
  if (!st.ambition) dit('chess-king', 'What is your ambition?', 'An ambition gives permanent bonuses, tier after tier.', 'Choose', 'ouvrir_onglet', { panneau: 'strategie', cle: 'ongletStrat', onglet: 'ambition' });
  const autres = [...S.pays.values()].filter(p => p.id !== m.id && !p.elimine);
  const miens = accordsDe(S, m.id);
  if (miens.length < (m.accords_max || 2) && autres.length > miens.length) dit('handshake', 'Trade: a free slot', `${miens.length} agreement${miens.length > 1 ? 's' : ''} out of ${m.accords_max || 2}: each agreement brings credits to both countries.`, 'Trade', 'ouvrir_onglet', { panneau: 'diplomatie', cle: 'ongletDiplo', onglet: 'commerce' });
  if (m.res[0] > Math.max(5000, b.prod[0] * 240)) dit('sack-dollar', 'Your money is idle', 'More than 4 hours of revenue in the treasury: build, research, or start a great project.', 'Great projects', 'ouvrir_onglet', { panneau: 'diplomatie', cle: 'ongletDiplo', onglet: 'projets' });
  return c;
}

const bouton = (x, cls = '') => `<button class="wf-btn petit ${cls}" data-act="${x.act}" ${Object.entries(x.data).map(([k, v]) => `data-${k}="${esc(v)}"`).join(' ')}>${esc(x.bouton)}</button>`;
const ligneConseil = x => `<div class="wf-ligne conseil"><span class="wf-ligne-ic">${ico(x.icone)}</span><div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(x.titre)}</div><div class="wf-ligne-sous">${esc(x.texte)}</div></div>${bouton(x)}</div>`;

// ══════════════════════════════════════════════════════════════════
// Missions du jour
// ══════════════════════════════════════════════════════════════════
export function progresMission(m, x) {
  return Math.max(0, Math.min(1, ((m.strat.compteurs?.[x.genre] || 0) - x.depart) / Math.max(1e-9, x.cible)));
}
function texteMission(S, x) {
  const d = (S.defs.strategie?.missions || []).find(k => k[0] === x.genre);
  return { ico: d?.[1] || 'bullseye', nom: (d?.[2] || x.genre).replace('{n}', fmt(x.cible)).replace('(s)', x.cible > 1 ? 's' : ''), aide: d?.[3] || '' };
}
/** Version courte, pour la carte des objectifs. */
export function missionsCourtes(S) {
  const m = S.moi;
  return (m.strat?.missions || []).map((x, k) => {
    const t = texteMission(S, x), p = progresMission(m, x);
    return `<li class="${x.recue ? 'fait' : p >= 1 ? 'actuel' : ''}">${ico(x.recue ? 'circle-check' : t.ico)}<span>${esc(t.nom)}</span>${x.recue ? '' : p >= 1 ? `<button class="wf-btn petit" data-act="mission_prime" data-k="${k}">Reward</button>` : `<small>${Math.floor(p * 100)} %</small>`}</li>`;
  }).join('');
}
function blocMissions(S) {
  const m = S.moi, st = m.strat || {};
  const minuit = (st.jour + 1) * 86400 - maintenant();
  const faites = (st.missions || []).filter(x => x.recue).length;
  return `${titre('Daily missions', 'bullseye', `<small>${faites}/3 · new ones in ${duree(Math.ceil(minuit / 60) * 60)}</small>`)}
  <div class="wf-liste">${(st.missions || []).map((x, k) => {
    const t = texteMission(S, x), p = progresMission(m, x);
    const n = Math.min(x.cible, (st.compteurs?.[x.genre] || 0) - x.depart);
    return `<div class="wf-ligne ${x.recue ? 'faite' : ''}"><span class="wf-ligne-ic">${ico(x.recue ? 'circle-check' : t.ico)}</span><div class="wf-ligne-corps">
      <div class="wf-ligne-titre">${esc(t.nom)}</div><div class="wf-ligne-sous">${x.recue ? 'Reward received' : `${fmt(Math.floor(n))} / ${fmt(x.cible)} · ${esc(t.aide)}`}</div>${x.recue ? '' : barre(p)}</div>
      ${x.recue ? '' : p >= 1 ? `<button class="wf-btn petit" data-act="mission_prime" data-k="${k}">${ico('gift')} Reward</button>`
        : !st.mission_changee ? `<button class="wf-btn-ic" data-act="mission_changer" data-k="${k}" title="Swap this mission (once a day)">${ico('rotate')}</button>` : ''}</div>`;
  }).join('')}</div>
  <div class="wf-note">Reward for each mission: ${effetsTexte(m.choix?.prime || [])} All three in one day: ${effetsTexte(m.choix?.prime_jour || [])}</div>`;
}

// ══════════════════════════════════════════════════════════════════
// Decision
// ══════════════════════════════════════════════════════════════════
export function contenuDecision(S) {
  const m = S.moi, d = m?.choix?.decision;
  if (!d) return '';
  return `<p class="wf-dec-texte">${esc(d.texte)}</p>
    <div class="wf-dec-choix">${d.choix.map((c, k) => `<button class="wf-dec" data-act="decider" data-id="${d.id}" data-k="${k}" ${c.prix > m.res[0] ? 'disabled' : ''}>
      <b>${esc(c.nom)}</b>
      ${c.effets.length ? effetsTexte(c.effets) : '<small>No effect</small>'}
      ${c.risque ? `<small class="wf-dec-risque">${ico('dice')} ${c.risque.p} % risk of failure${c.risque.effets.length ? '' : ' (nothing happens)'}</small>${c.risque.effets.length ? effetsTexte(c.risque.effets) : ''}` : ''}
      ${c.prix > m.res[0] ? '<small class="neg">Not enough credits</small>' : ''}</button>`).join('')}</div>
    <p class="wf-note">${ico('clock')} With no answer within ${duree(Math.ceil((d.limite - maintenant()) / 60) * 60)}, it will be “${esc(d.choix[d.defaut].nom)}”.</p>`;
}

// ══════════════════════════════════════════════════════════════════
// Panneau Strategie
// ══════════════════════════════════════════════════════════════════
export function panneauStrategie(S) {
  const m = S.moi;
  if (!m || !m.strat) return vide('Found your nation first.', 'flag');
  const def = S.defs.strategie, st = m.strat, ch = m.choix || {};
  const haut = onglets(S, 'ongletStrat', [['cap', 'Today', 'compass'], ['politiques', 'Policies', 'landmark', `${(st.politiques || []).length}/${ch.emplacements || 1}`], ['ambition', 'Ambition', 'chess-king'], ['medailles', 'Medals', 'medal', `${(st.medailles || []).length}/${def.medailles.length}`]]);
  const o = S.ongletStrat || 'cap';
  if (o === 'politiques') return haut + blocPolitiques(S);
  if (o === 'ambition') return haut + blocAmbition(S);
  if (o === 'medailles') {
    return `${haut}<p class="wf-note">Each medal gives 10 influence, and everyone sees it on your country's page.</p>
      <div class="wf-medailles">${def.medailles.map(d => { const a = (st.medailles || []).includes(d.id); return `<div class="wf-med ${a ? 'eue' : ''}">${ico(d.icone)}<b>${esc(d.nom)}</b><small>${esc(d.desc)}</small></div>`; }).join('')}</div>`;
  }
  const c = conseils(S).filter(x => x.act !== 'decision_voir' && x.act !== 'mission_prime').slice(0, 5);
  const enCours = (st.effets || []).filter(e => e.fin > maintenant());
  const mo = m.bilan.mods || {};
  const somme = Object.keys(NOMS_EF).filter(k => k !== 'opinion' && Math.abs(mo[k] || 0) >= 0.001).map(k => [k, mo[k]]);
  return `${haut}
  ${ch.decision ? `${titre(ch.decision.titre, ch.decision.icone, '<small>decision to make</small>')}${contenuDecision(S)}` : `<p class="wf-note">${ico('scale-balanced')} Next decision ${st.prochaine_decision > maintenant() ? `in about ${duree(Math.ceil((st.prochaine_decision - maintenant()) / 600) * 600)}` : 'very soon'}.</p>`}
  ${titre('Your adviser', 'user-tie')}
  <div class="wf-liste">${c.map(ligneConseil).join('') || vide('Nothing to report: the country is well run.', 'circle-check')}</div>
  ${blocMissions(S)}
  ${titre('Current bonuses and penalties', 'sliders')}
  ${somme.length ? effets(somme) : '<p class="wf-note">None yet: adopt a policy, choose an ambition.</p>'}
  ${enCours.length ? `<div class="wf-liste">${enCours.map(e => `<div class="wf-insp-ligne petit">${ico('clock')} ${esc(e.source)}: ${effets([[e.genre, e.v]])} for ${duree(Math.ceil((e.fin - maintenant()) / 60) * 60)} more</div>`).join('')}</div>` : ''}`;
}

function blocPolitiques(S) {
  const m = S.moi, def = S.defs.strategie, st = m.strat, max = m.choix?.emplacements || 1;
  const suivant = def.paliers_politiques[max - 1];
  return `<p class="wf-note">Only one policy per field, <b>${max} slot${max > 1 ? 's' : ''}</b> for now${suivant ? ` (the next one at ${suivant} technologies, you have ${m.techs.length})` : ''}. Adopting costs ${def.cout_politique} influence and freezes the field for ${def.delai_politique / 3600} h.</p>
  ${def.domaines.map(([dom, nom, ic]) => {
    const reste = (st.delais?.[dom] || 0) - maintenant();
    return `${titre(nom, ic, reste > 0 ? `<small>frozen for ${duree(Math.ceil(reste / 60) * 60)} more</small>` : '')}
    <div class="wf-pols">${def.politiques.filter(p => p.domaine === dom).map(p => {
      const actif = (st.politiques || []).includes(p.id);
      return `<div class="wf-pol ${actif ? 'actif' : ''}"><div class="wf-pol-tete">${ico(p.icone)}<b>${esc(p.nom)}</b>
        <button class="wf-btn petit ${actif ? 'secondaire' : ''}" data-act="politique" data-id="${p.id}" ${!actif && (reste > 0 || m.influence < def.cout_politique) ? 'disabled' : ''}>${actif ? 'Abandon' : 'Adopt'}</button></div>
        <p>${esc(p.desc)}</p>${effets(p.effets)}</div>`;
    }).join('')}</div>`;
  }).join('')}`;
}

function blocAmbition(S) {
  const m = S.moi, def = S.defs.strategie, st = m.strat;
  const reste = (st.ambition_delai || 0) - maintenant();
  return `<p class="wf-note">Only one ambition counts at a time: its bonuses grow at each of the three tiers and stay as long as you keep it. You can change it every 3 days; tiers already reached are not lost.${reste > 0 ? ` <b>Next change in ${duree(Math.ceil(reste / 60) * 60)}.</b>` : ''}</p>
  <div class="wf-pols">${def.ambitions.map(a => {
    const x = (m.choix?.ambitions || []).find(k => k.id === a.id) || { v: 0, seuils: a.seuils };
    const n = st.paliers?.[a.id] || 0, actif = st.ambition === a.id;
    const but = x.seuils[Math.min(2, n)];
    return `<div class="wf-pol ${actif ? 'actif' : ''}"><div class="wf-pol-tete">${ico(a.icone)}<b>${esc(a.nom)}</b><span class="wf-paliers">${[1, 2, 3].map(k => `<i class="${n >= k ? 'ok' : ''}"></i>`).join('')}</span>
      ${actif ? '<span class="wf-puce accent">Your ambition</span>' : `<button class="wf-btn petit" data-act="ambition" data-id="${a.id}" ${reste > 0 ? 'disabled' : ''}>Choose</button>`}</div>
      <p>${esc(a.desc)}</p>
      <div class="wf-ligne-sous">${n >= 3 ? 'All three tiers have been reached.' : `Tier ${n + 1}: ${fmt(Math.floor(x.v))} / ${fmt(but)} ${esc(a.mesure)}`}</div>${barre(n >= 3 ? 1 : x.v / Math.max(1e-9, but))}
      <div class="wf-ligne-sous">Per tier: ${effets(a.bonus)}</div></div>`;
  }).join('')}</div>`;
}

// ══════════════════════════════════════════════════════════════════
// Panneau Diplomatie
// ══════════════════════════════════════════════════════════════════
const resDef = (S, id) => (S.defs.conseil?.resolutions || []).find(r => r.id === id);
export function accordsDe(S, id) {
  return (S.diplo?.accords || []).filter(x => x.a === id || x.b === id).map(x => (x.a === id ? x.b : x.a));
}
export const embargoContre = (S, de, contre) => (S.diplo?.embargos || []).some(e => e.de === de && e.contre === contre);

export const suzerainDe = (S, id) => (S.diplo?.vassaux || []).find(l => l.vassal === id)?.suzerain;
export const vassauxDe = (S, id) => (S.diplo?.vassaux || []).filter(l => l.suzerain === id);
/** Meme camp : meme bloc, suzerain et vassal, ou vassaux du meme suzerain. */
export function allies(S, a, b) {
  if (!a || !b) return false;
  if (a.bloc != null && a.bloc === b.bloc) return true;
  const sa = suzerainDe(S, a.id), sb = suzerainDe(S, b.id);
  return sa === b.id || sb === a.id || (sa != null && sa === sb);
}
/** Puce « Vassal de … » ou « Suzerain de … ». */
export function puceVassal(S, p) {
  const s = suzerainDe(S, p.id), v = vassauxDe(S, p.id);
  if (s != null) return `<span class="wf-puce">${ico('link')} Vassal of ${esc(S.pays.get(s)?.nom || '?')}</span>`;
  return v.length ? `<span class="wf-puce accent">${ico('crown')} Overlord of ${v.length} countries</span>` : '';
}

/** Ce que propose l'autre pays, vu par celui qui recoit. */
export function texteProposition(x) {
  const n = fmt(x.montant || 0);
  if (x.genre === 'alliance') return 'offers you an alliance';
  if (x.genre === 'pna') return 'offers you a non-aggression pact';
  if (x.genre === 'commerce') return 'offers you a trade agreement';
  return { paie: `offers you peace and pays you ${n} credits`, exige: `accepts peace for ${n} credits`, rend: 'offers you peace and gives back your provinces', recupere: 'accepts peace if you give back its provinces', vassalise: 'will accept peace if you surrender and become their vassal', soumet: 'surrenders and offers to become your vassal' }[x.clause] || 'offers you peace';
}

export function panneauDiplomatie(S) {
  const m = S.moi;
  if (!m) return vide('Found your nation first.', 'flag');
  const guerres = [...S.pays.values()].filter(p => !p.elimine && S.relations[p.id]?.etat === 'guerre');
  const recues = S.propositions.filter(x => x.a === m.id);
  const haut = onglets(S, 'ongletDiplo', [['nations', 'Nations', 'earth-europe', recues.length || ''], ['commerce', 'Trade', 'handshake', accordsDe(S, m.id).length || ''], ['conseil', 'World Council', 'building-columns', S.diplo?.resolution ? '1' : ''], ['guerres', 'Wars', 'burst', guerres.length || ''], ['vassaux', 'Vassals', 'crown', vassauxDe(S, m.id).length || ''], ['projets', 'Great projects', 'monument']]);
  const o = S.ongletDiplo || 'nations';
  if (o === 'commerce') return haut + blocCommerce(S);
  if (o === 'conseil') return haut + blocConseil(S);
  if (o === 'guerres') return haut + blocGuerres(S, guerres);
  if (o === 'projets') return haut + blocProjets(S);
  if (o === 'vassaux') return haut + blocVassaux(S);
  return haut + listeNations(S);
}

function blocCommerce(S) {
  const m = S.moi, b = m.bilan;
  const miens = accordsDe(S, m.id), max = m.accords_max || 2;
  const revenu = Object.fromEntries((b.partenaires || []).map(([id, v]) => [id, v]));
  const autres = [...S.pays.values()].filter(p => p.id !== m.id && !p.elimine && !miens.includes(p.id)).sort((x, y) => y.pop - x.pop);
  const subis = (S.diplo?.embargos || []).filter(e => e.contre === m.id), imposes = (S.diplo?.embargos || []).filter(e => e.de === m.id);
  const envoye = id => S.propositions.some(x => x.de === m.id && x.a === id && x.genre === 'commerce');
  return `<p class="wf-note">A trade agreement brings credits to <b>both</b> countries, every minute, depending on the size of their economies (25 % more between allies). War or an embargo ends it.</p>
  ${titre('Your agreements', 'handshake', `<small>${miens.length} out of ${max} · ${signe(b.commerce || 0)} credits/min</small>`)}
  <div class="wf-liste">${miens.map(id => { const p = S.pays.get(id); return `<div class="wf-ligne">${drapeau(p, 30)}<div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(p?.nom)}</div><div class="wf-ligne-sous">${signe(revenu[id] || 0)} credits per minute</div></div>
    <button class="wf-btn petit secondaire" data-act="accord_rompre" data-pays="${id}" title="Costs 5 influence">End it</button></div>`; }).join('') || vide('No agreement yet. Offer one below.', 'handshake')}</div>
  ${subis.length ? `<div class="wf-avert">${ico('ban')} Embargo by ${subis.map(e => esc(S.pays.get(e.de)?.nom || '?')).join(', ')}: −${Math.min(20, subis.length * 4)} % credits.</div>` : ''}
  ${titre('Possible partners', 'scale-balanced')}
  <div class="wf-liste">${autres.map(p => {
    const guerre = S.relations[p.id]?.etat === 'guerre', emb = embargoContre(S, m.id, p.id), subi = embargoContre(S, p.id, m.id);
    const n = accordsDe(S, p.id).length;
    return `<div class="wf-ligne conseil">${drapeau(p, 30)}<div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(p.nom)}</div><div class="wf-ligne-sous">${guerre ? 'At war with you' : emb ? 'Under your embargo' : subi ? 'Has imposed an embargo on you' : `${n} trade agreement${n > 1 ? 's' : ''}`}</div></div>
      ${!guerre && !emb && !subi ? `<button class="wf-btn petit" data-act="proposer" data-pays="${p.id}" data-genre="commerce" ${envoye(p.id) || miens.length >= max ? 'disabled' : ''}>${envoye(p.id) ? 'Offered' : 'Offer'}</button>` : ''}
      ${allies(S, m, p) ? '' : `<button class="wf-btn petit ${emb ? '' : 'danger'}" data-act="embargo" data-pays="${p.id}">${emb ? 'Lift the embargo' : 'Embargo'}</button>`}</div>`;
  }).join('') || vide('No other nation to trade with.', 'earth-europe')}</div>
  <p class="wf-note">${ico('ban')} Embargo: 25 influence. The target loses 4 % of its credits (20 % at most if several join in), you lose 1 %.${imposes.length ? ` You are imposing ${imposes.length}.` : ''}</p>`;
}

function blocConseil(S) {
  const m = S.moi, def = S.defs.conseil, d = S.diplo || {}, r = d.resolution;
  const lois = (d.lois || []).filter(l => l.fin > maintenant());
  let vote = vide('No vote in progress. Propose a resolution below.', 'check-to-slot');
  if (r) {
    const x = resDef(S, r.genre);
    const v = Object.entries(r.votes);
    const pour = v.filter(([, k]) => k[0]).reduce((a, [, k]) => a + k[1], 0), contre = v.filter(([, k]) => !k[0]).reduce((a, [, k]) => a + k[1], 0);
    const mien = r.votes[m.id];
    vote = `<div class="wf-pol actif"><div class="wf-pol-tete">${ico(x?.icone)}<b>${esc(x?.nom)}${r.cible != null ? ` : ${esc(S.pays.get(r.cible)?.nom || '?')}` : ''}</b></div>
      <p>${esc(x?.desc)}</p>
      <div class="wf-ligne-sous">Proposed by ${esc(S.pays.get(r.auteur)?.nom || '?')} · voting ends in ${duree(Math.ceil((r.fin - maintenant()) / 60) * 60)}</div>
      <div class="wf-vote"><div style="width:${pour + contre ? pour / (pour + contre) * 100 : 50}%"></div></div>
      <div class="wf-vote-txt"><span class="pos">${pour} votes for</span><span class="neg">${contre} votes against</span></div>
      <div class="wf-boutons"><button class="wf-btn ${mien?.[0] === true ? '' : 'secondaire'}" data-act="voter" data-pour="1">${ico('check')} For</button>
      <button class="wf-btn ${mien?.[0] === false ? 'danger' : 'secondaire'}" data-act="voter" data-pour="0">${ico('xmark')} Against</button></div></div>`;
  }
  const cibles = [...S.pays.values()].filter(p => !p.elimine);
  return `<p class="wf-note">One resolution at a time, 24 h of voting, at least two voters. You have <b>${m.voix || 1} vote(s)</b>: one for everybody, plus embassies, influence and the International seat.</p>
  ${titre('Vote in progress', 'check-to-slot')}${vote}
  ${lois.length ? titre('In force', 'gavel') + `<div class="wf-liste">${lois.map(l => { const x = resDef(S, l.genre); return `<div class="wf-ligne"><span class="wf-ligne-ic">${ico(x?.icone)}</span><div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(x?.nom)}${l.cible != null ? ` : ${esc(S.pays.get(l.cible)?.nom || '?')}` : ''}</div><div class="wf-ligne-sous">${esc(x?.desc)} ${duree(Math.ceil((l.fin - maintenant()) / 60) * 60)} left.</div></div></div>`; }).join('')}</div>` : ''}
  ${titre('Propose a resolution', 'file-contract', `<small>${def.cout_resolution} influence</small>`)}
  <div class="wf-liste">${def.resolutions.map(x => `<div class="wf-ligne conseil"><span class="wf-ligne-ic">${ico(x.icone)}</span><div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(x.nom)} <small>${x.jours} days</small></div><div class="wf-ligne-sous">${esc(x.desc)}</div>
    ${x.cible ? `<select id="res-${x.id}" data-garder class="wf-qte large">${cibles.filter(p => x.id !== 'sanctions' || p.id !== m.id).map(p => `<option value="${p.id}">${esc(p.nom)}</option>`).join('')}</select>` : ''}</div>
    <button class="wf-btn petit" data-act="resolution" data-id="${x.id}" ${x.cible ? `data-champ="res-${x.id}"` : ''} ${r || m.influence < def.cout_resolution ? 'disabled' : ''}>Offer</button></div>`).join('')}</div>`;
}

function blocGuerres(S, guerres) {
  const m = S.moi;
  return `<p class="wf-note">A war lasting more than two days wears down morale on both sides. Peace can have a price: reparations or returned provinces. It is followed by a 24 h truce.</p>
  <div class="wf-liste">${guerres.map(p => {
    const r = S.relations[p.id], [moi, lui] = r.prises || [0, 0];
    const jours = (maintenant() - r.depuis) / 86400;
    const envoyee = S.propositions.find(x => x.de === m.id && x.a === p.id && x.genre === 'paix');
    const recue = S.propositions.find(x => x.a === m.id && x.de === p.id && x.genre === 'paix');
    return `<div class="wf-pol"><div class="wf-pol-tete">${drapeau(p, 30)}<b>${esc(p.nom)}</b><small>${jours < 1 ? 'since today' : `for ${Math.floor(jours)} day${jours >= 2 ? 's' : ''}`}</small></div>
      <div class="wf-vote"><div style="width:${moi + lui ? moi / (moi + lui) * 100 : 50}%"></div></div>
      <div class="wf-vote-txt"><span class="pos">${fmt(moi)} provinces taken</span><span class="neg">${fmt(lui)} lost</span></div>
      ${recue ? `<div class="wf-ligne-sous">${ico('envelope')} ${esc(p.nom)} ${texteProposition(recue)}.</div>` : ''}
      <div class="wf-boutons">${recue ? `<button class="wf-btn petit" data-act="repondre" data-pays="${p.id}" data-genre="paix" data-accepte="1">Accept</button>` : ''}
      <button class="wf-btn petit ${recue ? 'secondaire' : ''}" data-act="paix_form" data-pays="${p.id}">${ico('dove')} ${envoyee ? 'Change your offer' : 'Offer peace'}</button>
      <button class="wf-btn petit secondaire" data-act="voir" data-case="${p.capitale}">${ico('location-crosshairs')} View</button></div>${ligneBlocus(S, p)}</div>`;
  }).join('') || vide('You are not at war with anyone.', 'dove')}</div>${autresBlocus(S)}`;
}

function blocVassaux(S) {
  const m = S.moi, s = suzerainDe(S, m.id), v = vassauxDe(S, m.id);
  const lien = l => { const p = S.pays.get(l.vassal), par = S.pays.get(l.suzerain); return `<div class="wf-ligne">${drapeau(p, 30)}<div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(p?.nom)}</div><div class="wf-ligne-sous">Vassal of ${esc(par?.nom || '?')}</div></div></div>`; };
  const mien = (S.diplo?.vassaux || []).find(l => l.vassal === m.id);
  const attente = mien ? mien.depuis + 86400 - maintenant() : 0;
  const autres = (S.diplo?.vassaux || []).filter(l => l.vassal !== m.id && l.suzerain !== m.id);
  const moi = s == null ? '' : `${titre('Your overlord', 'link')}
    <div class="wf-pol"><div class="wf-pol-tete">${drapeau(S.pays.get(s), 30)}<b>${esc(S.pays.get(s)?.nom || '?')}</b></div>
      <p>You pay them ${fmt(-(m.bilan.tribut || 0), 1)} credits per minute. They defend you and you follow them in their wars.</p>
      <div class="wf-boutons"><button class="wf-btn petit" data-act="vassal_racheter" ${m.res[0] < m.rancon ? 'disabled' : ''}>${ico('coins')} Buy back my freedom: ${fmt(m.rancon || 0)} credits</button>
      <button class="wf-btn petit danger" data-act="vassal_revolte" ${attente > 0 ? 'disabled' : ''}>${ico('burst')} Declare independence</button></div>
      ${attente > 0 ? `<div class="wf-ligne-sous">Revolt possible in ${duree(Math.ceil(attente / 60) * 60)}.</div>` : ''}</div>`;
  return `<p class="wf-note">A war can end with a <b>surrender</b>, always chosen by the loser. The vassal keeps their country, pays 10% of their credits to their overlord, follows them to war and is defended by them. They can no longer declare war. They become free again by paying a ransom, or by revolting: the war then resumes.</p>
  ${moi}
  ${s != null ? '' : `${titre('Your vassals', 'crown', v.length ? `<small>${signe(m.bilan.tribut || 0)} credits/min</small>` : '')}
  <div class="wf-liste">${v.map(l => { const p = S.pays.get(l.vassal); return `<div class="wf-ligne">${drapeau(p, 30)}<div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(p?.nom)}</div><div class="wf-ligne-sous">${p?.cases ?? 0} provinces</div></div>
    <button class="wf-btn petit secondaire" data-act="vassal_liberer" data-pays="${l.vassal}">Free</button></div>`; }).join('') || vide('No vassals. During a war, ask the enemy to surrender in your peace offer.', 'crown')}</div>`}
  ${autres.length ? titre('Elsewhere in the world', 'earth-europe') + `<div class="wf-liste">${autres.map(lien).join('')}</div>` : ''}`;
}

function blocProjets(S) {
  const m = S.moi, def = S.defs.conseil, d = S.diplo || {};
  const mien = (d.chantiers || []).find(c => c.pays === m.id);
  return `<p class="wf-note">Only one of each project <b>in the world</b>. The first to finish gets its bonuses forever… or until someone takes its capital. The others get back 70 % of what they spent. One project at a time.</p>
  <div class="wf-pols">${def.projets.map(p => {
    const proprio = d.projets?.[p.id], course = (d.chantiers || []).filter(c => c.projet === p.id).sort((a, b) => b.p - a.p);
    const moi = course.find(c => c.pays === m.id);
    const sansTech = p.tech && !m.techs.includes(p.tech);
    const nomT = p.tech ? S.defs.techs.find(t => t.id === p.tech)?.nom : '';
    const temps = moi ? Math.min(1, (maintenant() - moi.debut) / (p.jours * 86400)) : 0;
    return `<div class="wf-pol ${proprio === m.id ? 'actif' : ''}"><div class="wf-pol-tete">${ico(p.icone)}<b>${esc(p.nom)}</b>
      ${proprio != null ? `<span class="wf-puce ${proprio === m.id ? 'accent' : ''}">${proprio === m.id ? 'Yours' : esc(S.pays.get(proprio)?.nom || '?')}</span>` : ''}</div>
      <p>${esc(p.desc)}</p>${effets(p.effets)}
      ${proprio != null ? '' : `<div class="wf-ligne-sous">${fmt(p.credits)} credits · ${fmt(p.minerais)} ore · at least ${p.jours} days</div>
      ${moi ? `<div class="wf-proj-l"><span>Credits ${fmt(moi.credits)}</span>${barre(moi.credits / p.credits)}</div><div class="wf-proj-l"><span>Ore ${fmt(moi.minerais)}</span>${barre(moi.minerais / p.minerais)}</div><div class="wf-proj-l"><span>Works ${Math.floor(temps * 100)} %</span>${barre(temps)}</div>` : ''}
      ${course.filter(c => c.pays !== m.id).map(c => `<div class="wf-ligne-sous">${ico('flag-checkered')} ${esc(S.pays.get(c.pays)?.nom || '?')} is at ${Math.floor(c.p * 100)} %</div>`).join('')}
      ${sansTech ? `<div class="wf-raison">Technology: ${esc(nomT)}</div>` : mien && !moi ? '' : `<div class="wf-boutons">
        ${[[0.1, '10 %'], [0.5, '50 %'], [1, 'All']].map(([f, t]) => `<button class="wf-btn petit ${f === 0.5 ? '' : 'secondaire'}" data-act="projet" data-id="${p.id}" data-part="${f}">${moi ? 'Invest' : 'Start with'} ${t === 'All' ? 'everything' : t + ' of your treasury'}</button>`).join('')}
        ${moi ? `<button class="wf-btn petit danger" data-act="projet_abandonner" data-id="${p.id}">Abandon</button>` : ''}</div>`}`}</div>`;
  }).join('')}</div>`;
}

/** Fiche publique d'un pays : cap politique, ambition, medailles, projets. */
export function profilStrategique(S, p) {
  const def = S.defs.strategie;
  if (!def) return '';
  const pol = (p.politiques || []).map(id => def.politiques.find(x => x.id === id)).filter(Boolean);
  const amb = def.ambitions.find(a => a.id === p.ambition);
  const med = (p.medailles || []).map(id => def.medailles.find(x => x.id === id)).filter(Boolean);
  const proj = Object.entries(S.diplo?.projets || {}).filter(([, q]) => q === p.id).map(([id]) => S.defs.conseil.projets.find(x => x.id === id)).filter(Boolean);
  const l = [...(amb ? [[amb.icone, 'Ambition: ' + amb.nom]] : []), ...pol.map(x => [x.icone, x.nom]), ...proj.map(x => [x.icone, x.nom])];
  const vassal = puceVassal(S, p);
  return `${vassal ? `<div class="wf-puces">${vassal}</div>` : ''}${l.length ? `<div class="wf-puces">${l.map(([i, t]) => `<span class="wf-puce">${ico(i)}${esc(t)}</span>`).join('')}</div>` : ''}
    ${med.length ? `<div class="wf-med-rang">${med.map(x => `<span title="${esc(x.nom)} : ${esc(x.desc)}">${ico(x.icone)}</span>`).join('')}</div>` : ''}`;
}
