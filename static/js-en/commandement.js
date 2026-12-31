// Fichier fabrique par outils/langue/fabriquer.js : ne pas modifier a la main.
// ══════════════════════════════════════════════════════════════════
// commandement.js — Generaux, satellites, blocus et reseau de transport
// Comme panneaux.js : du HTML, et des boutons data-act lus par jeu.js.
// ══════════════════════════════════════════════════════════════════

import { ico, esc, fmt, duree } from './util.js';
import { drapeau, titre, vide, barre } from './panneaux.js';

const nb = (n, d = 0) => (+n || 0).toFixed(d);
const niveauDe = (S, g) => S.defs.generaux.niveaux.filter(x => g.xp >= x).length;
const nomDe = (S, id) => S.pays.get(id)?.nom || '?';
const reste = (S, t) => Math.max(0, t - (S.temps || 0)) / (S.vitesse || 1);
/** Ma flotte au port : [[type, nombre]]. */
export const navires = S => Object.entries(S.moi?.materiel || {}).filter(([t, n]) => n > 0 && S.defs.unites.find(u => u.id === t)?.domaine === 'mer');
export const nbNavires = S => navires(S).reduce((a, [, n]) => a + n, 0);

// ── Generaux ──────────────────────────────────────────────────────
function etoiles(n) {
  return `<span class="wf-etoiles" title="Level ${n} of 5">${[1, 2, 3, 4, 5].map(k => `<i class="${k <= n ? 'pleine' : ''}">${ico('star')}</i>`).join('')}</span>`;
}

export function blocGeneraux(S) {
  const m = S.moi, def = S.defs.generaux, l = m.generaux || [], max = m.generaux_max || 1;
  const fronts = (S.attaques || []).filter(a => a.cible != null && !a.bateau && (a.de === m.id || a.cible === m.id));
  const place = l.length < max, prix = m.general_prix || 0;
  const cher = m.res[0] < prix || m.influence < def.influence;
  return `${titre('Generals', 'medal', `<small>${l.length} of ${max}</small>`)}
  <p class="wf-aide">A general leads a front and strengthens your soldiers according to their style. They gain experience in battle, but can be wounded or die in defeat. Without orders, they join your fronts on their own, <b>even while you are offline</b>.</p>
  <div class="wf-liste">${l.map(g => {
    const st = def.styles.find(x => x[0] === g.style) || def.styles[0], n = niveauDe(S, g), suivant = def.niveaux[n];
    const blesse = reste(S, g.blesse || 0), f = fronts.find(a => a.id === g.front);
    const ou = blesse > 0 ? `Wounded, back in ${duree(blesse)}` : f ? `${f.de === m.id ? 'Offensive against' : 'Defence against'} ${esc(nomDe(S, f.de === m.id ? f.cible : f.de))}` : 'In reserve';
    return `<div class="wf-ligne"><span class="wf-ligne-ic">${ico(blesse > 0 ? 'bed-pulse' : st[2])}</span><div class="wf-ligne-corps">
      <div class="wf-ligne-titre">${esc(g.nom)} ${etoiles(n)}</div>
      <div class="wf-ligne-sous">${esc(def.grades[n - 1])} · ${esc(st[1].toLowerCase())} style${g.victoires ? ` · ${g.victoires} win${g.victoires > 1 ? 's' : ''}` : ''}</div>
      <div class="wf-ligne-sous">${ou}</div>
      ${suivant ? barre((g.xp - def.niveaux[n - 1]) / (suivant - def.niveaux[n - 1])) : ''}</div>
      ${f ? `<button class="wf-btn-ic" data-act="bataille_ouvrir" data-id="${f.id}" title="See the battle">${ico('explosion')}</button>` : ''}
      <button class="wf-btn-ic" data-act="general_renvoyer" data-id="${g.id}" data-nom="${esc(g.nom)}" title="Retire">${ico('xmark')}</button></div>`;
  }).join('') || vide('No general yet. Appoint the first one below.', 'medal')}</div>
  ${place ? `<div class="wf-form"><input id="general-nom" data-garder maxlength="24" placeholder="Name (your choice, or leave empty)">
    <div class="wf-styles">${def.styles.map(([id, nom, ic, desc]) => `<button class="wf-btn secondaire" data-act="general_nommer" data-style="${id}" ${cher ? 'disabled' : ''}>${ico(ic)}<span><b>${esc(nom)}</b><small>${esc(desc)}</small></span></button>`).join('')}</div>
    <p class="wf-note">Appointing costs ${fmt(prix)} credits and ${def.influence} influence.</p></div>`
    : `<p class="wf-note">${max >= 5 ? 'Your general staff is complete.' : 'One more general for every 3 barracks levels, five at most.'}</p>`}`;
}

/** Dans la fenetre de bataille : qui commande mon camp. */
export function generalBataille(S, a) {
  const l = S.moi?.generaux || [];
  if (!l.length) return '';
  const g = l.find(x => x.front === a.id), st = g && S.defs.generaux.styles.find(x => x[0] === g.style);
  const libres = l.filter(x => x !== g && reste(S, x.blesse || 0) <= 0);
  return `<div class="wf-aide">${ico('medal')} ${g ? `<b>${esc(g.nom)}</b> in command, ${esc(st[1].toLowerCase())} style ${etoiles(niveauDe(S, g))}` : 'No general on this front.'}
    ${libres.map(x => `<button class="wf-lien" data-act="general_front" data-id="${x.id}" data-front="${a.id}">Send ${esc(x.nom)}</button>`).join(' · ')}</div>`;
}

// ── Satellites ────────────────────────────────────────────────────
export function blocSatellites(S) {
  const m = S.moi, l = m.satellites || [], max = m.satellites_max || 0;
  const tech = m.techs.includes('ind_spatial');
  const autres = [...S.pays.values()].filter(p => p.id !== m.id && !p.elimine).sort((a, b) => (S.relations[b.id]?.etat === 'guerre') - (S.relations[a.id]?.etat === 'guerre') || a.nom.localeCompare(b.nom));
  const choix = (id, sel) => `<select id="${id}" ${sel == null ? 'data-garder' : ''} class="wf-qte large">${autres.map(p => `<option value="${p.id}" ${p.id === sel ? 'selected' : ''}>${esc(p.nom)}</option>`).join('')}</select>`;
  const tete = `<div id="wf-satellites"></div>${titre('Satellites', 'satellite', `<small>${l.length} of ${max}</small>`)}`;
  if (!max && !l.length) return `${tete}<p class="wf-aide">${tech ? 'Build a <b>space centre</b> (Defence category) to launch satellites.' : 'See a whole country, guide your missiles better, be warned of launches: research the <b>Space programme</b> (industry branch).'}</p>`;
  return `${tete}
  <div class="wf-liste">${l.map(s => {
    const d = S.defs.satellites.find(x => x.id === s.genre), att = reste(S, s.pret), r = m.renseignements?.[s.cible];
    const mat = r && Object.entries(r.materiel).filter(([, n]) => n > 0).map(([t, n]) => [S.defs.unites.find(u => u.id === t), n]).filter(x => x[0]).sort((a, b) => b[1] * b[0].puissance - a[1] * a[0].puissance);
    return `<div class="wf-ligne"><span class="wf-ligne-ic">${ico(d?.icone || 'satellite')}</span><div class="wf-ligne-corps">
      <div class="wf-ligne-titre">${esc(d?.nom)}${s.cible != null ? ` : ${esc(nomDe(S, s.cible))}` : ''}</div>
      <div class="wf-ligne-sous">${att > 0 ? `Reaching orbit, ${duree(att)}` : `In service, ${duree(Math.max(0, s.fin - Date.now() / 1000))} left`}</div>
      ${r ? `<div class="wf-ligne-sous">${ico('person-military-rifle')} ${fmt(r.troupes)} soldiers${mat.length ? ' · ' + mat.slice(0, 6).map(([u, n]) => `${fmt(n)} ${esc(u.nom)}`).join(', ') : ''}</div>` : ''}
      ${s.genre === 'observation' ? `<div class="wf-boutons">${choix('sat-vise-' + s.id, s.cible)}<button class="wf-btn petit secondaire" data-act="satellite_viser" data-id="${s.id}">Watch this country</button></div>` : ''}</div></div>`;
  }).join('') || vide('No satellite in orbit.', 'satellite')}</div>
  ${l.length >= max ? '<p class="wf-note">Two satellites per space centre level, six at most.</p>' : `<div class="wf-liste">${S.defs.satellites.map(d => {
    const deja = d.id !== 'observation' && l.some(s => s.genre === d.id);
    const cher = m.res[0] < d.credits || m.res[2] < d.minerais || m.res[5] < d.rares;
    return `<div class="wf-ligne conseil"><span class="wf-ligne-ic">${ico(d.icone)}</span><div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(d.nom)} <small>${d.jours} days</small></div>
      <div class="wf-ligne-sous">${esc(d.desc)}</div><div class="wf-ligne-sous">${fmt(d.credits)} credits · ${fmt(d.minerais)} ores · ${fmt(d.rares)} rare minerals</div>
      ${d.id === 'observation' && autres.length ? choix('sat-cible') : ''}</div>
      <button class="wf-btn petit" data-act="satellite_lancer" data-genre="${d.id}" ${deja || cher || (d.id === 'observation' && !autres.length) ? 'disabled' : ''}>${deja ? 'In orbit' : 'Launch'}</button></div>`;
  }).join('')}</div>`}`;
}

// ── Blocus ────────────────────────────────────────────────────────
export const blocus = S => S.blocus || [];
export const blocusDe = (S, de, contre) => blocus(S).find(b => b.de === de && b.contre === contre);

/** Dans l'onglet Guerres, pour l'ennemi p. */
export function ligneBlocus(S, p) {
  const m = S.moi, mien = blocusDe(S, m.id, p.id), subi = blocusDe(S, p.id, m.id), n = nbNavires(S);
  let h = '';
  if (subi) h += `<div class="wf-avert">${ico('anchor')} ${subi.actif ? `${subi.navires} ships are blockading your ports: trade, market and landings are affected.` : `A fleet is approaching your ports: ${duree(subi.reste / (S.vitesse || 1))}.`}</div>
    <div class="wf-boutons">${subi.actif ? `<button class="wf-btn petit danger" data-act="blocus_briser" data-pays="${p.id}">${ico('ship')} Drive off the fleet</button>` : ''}
    <button class="wf-btn petit secondaire" data-act="voir" data-case="${subi.case}">${ico('location-crosshairs')} See the fleet</button></div>`;
  if (mien) h += `<div class="wf-ligne-sous">${ico('anchor')} ${mien.actif ? `Your ${mien.navires} ships are blockading its ports.` : `Your fleet arrives in ${duree(mien.reste / (S.vitesse || 1))}.`}</div>
    <div class="wf-boutons"><button class="wf-btn petit secondaire" data-act="blocus_lever" data-pays="${p.id}">${ico('anchor')} Recall the fleet</button><button class="wf-btn petit secondaire" data-act="voir" data-case="${mien.case}">${ico('location-crosshairs')} See the fleet</button></div>`;
  else if (n) h += `<div class="wf-boutons"><button class="wf-btn petit danger" data-act="blocus_form" data-pays="${p.id}">${ico('anchor')} Blockade its ports</button></div>`;
  return h;
}

/** Autres blocus du monde, ou mon camp peut intervenir. */
export function autresBlocus(S) {
  const m = S.moi, l = blocus(S).filter(b => b.actif && b.de !== m.id && b.contre !== m.id);
  if (!l.length) return '';
  return `${titre('Blockades around the world', 'anchor')}<div class="wf-liste">${l.map(b => `<div class="wf-ligne">${drapeau(S.pays.get(b.de), 30)}<div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(nomDe(S, b.de))} is blockading ${esc(nomDe(S, b.contre))}</div><div class="wf-ligne-sous">${b.navires} ships</div></div>
    ${S.relations[b.de]?.etat === 'guerre' ? `<button class="wf-btn petit" data-act="blocus_briser" data-pays="${b.de}">Drive off</button>` : ''}
    <button class="wf-btn-ic" data-act="voir" data-case="${b.case}">${ico('location-crosshairs')}</button></div>`).join('')}</div>`;
}

/** Menu rond sur une flotte de blocus. */
export function menuFlotte(S, i) {
  const m = S.moi, b = m && blocus(S).find(x => x.actif && S.g.distance(x.case, i) <= 3);
  if (!b) return [];
  const data = { pays: b.contre };
  if (b.de === m.id) return [{ ico: 'anchor', label: 'Recall the fleet', info: `${b.navires} ships off ${nomDe(S, b.contre)}`, act: 'blocus_lever', data }];
  if (S.relations[b.de]?.etat !== 'guerre') return [];
  const l = [{ ico: 'ship', label: 'Drive off the fleet', info: `${b.navires} ships from ${nomDe(S, b.de)} · ${nbNavires(S)} of yours`, act: 'blocus_briser', data: { pays: b.de }, danger: true }];
  const mis = (S.defs.missiles || []).filter(d => d.antinavire && (m.materiel?.[d.id] || 0) > 0);
  if (mis.length) l.push({ ico: 'rocket', label: 'Anti-ship missile', danger: true, sous: mis.map(d => ({ ico: 'rocket', label: S.defs.unites.find(u => u.id === d.id)?.nom, info: `${fmt(m.materiel[d.id])} in stock`, act: 'tirer_ici', data: { genre: d.id, case: b.case, ogive: 'conventionnelle' }, danger: true })) });
  return l;
}

// ── Routes et voies ferrees ───────────────────────────────────────
export function blocReseau(S) {
  const r = S.moi.reseau || {};
  if (!r.total) return '';
  const part = r.relies / r.total;
  return `${titre('Roads and trains', 'road', `<small>+${nb(r.bonus * 100, 1)}% production</small>`)}
  <p class="wf-aide">Your country connects its buildings to the capital by itself. A building connected by road produces 10% more, by rail 20%, and your reinforcements arrive faster. A captured or bombed tile cuts the line.</p>
  <div class="wf-stats">
    <div class="wf-stat ${part < 0.5 ? 'alerte' : ''}">${ico('road')}<b>${r.relies} / ${r.total}</b><span>Buildings connected</span>${barre(part)}</div>
    <div class="wf-stat">${ico('train')}<b>${r.rail}</b><span>By rail</span></div>
    <div class="wf-stat ${r.coupures ? 'alerte' : ''}">${ico('road-barrier')}<b>${r.coupures}</b><span>Cut${r.coupures > 1 ? 's' : ''}</span></div>
  </div>`;
}
