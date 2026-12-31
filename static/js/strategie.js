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
  credits: 'Crédits', minerais: 'Minerais', vitesse: 'Construction', recherche: 'Recherche', influence: 'Influence', croissance: 'Natalité',
  troupes: 'Troupes maximum', attaque: 'Attaque', defense: 'Défense', entretien: 'Entretien de l\'armée', commerce: 'Commerce', opinion: 'Opinion',
};
const maintenant = () => Date.now() / 1000;

/** Etiquettes vertes ou rouges d'une liste d'effets [genre, valeur]. */
export function effets(liste) {
  return `<div class="wf-efs">${liste.map(([g, v]) => {
    const bon = g === 'entretien' ? v < 0 : v > 0;
    const n = g === 'opinion' ? Math.abs(v) : Math.round(Math.abs(v) * 1000) / 10 + ' %';
    return `<span class="wf-ef ${bon ? 'bon' : 'mal'}">${esc(NOMS_EF[g] || g)} ${v > 0 ? '+' : '−'}${String(n).replace('.', ',')}</span>`;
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
  if (ch.decision) dit(ch.decision.icone, ch.decision.titre, 'Une décision vous attend.', 'Décider', 'decision_voir');
  if (m.res[0] <= 0 && b.conso[0] > b.prod[0]) dit('triangle-exclamation', 'Caisses vides', 'Vos dépenses dépassent vos recettes : vos soldats vont déserter. Vendez des minerais, baissez l\'entretien ou montez un peu la TVA.', 'Marché', 'ouvrir', { panneau: 'marche' });
  if (guerres && m.troupes < b.troupes_max * 0.25) dit('person-military-rifle', 'Armée affaiblie en pleine guerre', `${fmt(m.troupes)} soldats sur ${fmt(b.troupes_max)} : recrutez avant d'attaquer.`, 'Population', 'ouvrir', { panneau: 'population' });
  if (b.elec_ratio < 0.999) dit('bolt', 'Pas assez d\'électricité', `Vos bâtiments tournent à ${Math.round(b.elec_ratio * 100)} %. Construisez une centrale thermique ou un parc solaire.`, 'Mon pays', 'ouvrir', { panneau: 'pays' });
  if (!m.recherche) dit('flask', 'Aucune recherche en cours', `${fmt(m.recherche_stock)} points attendent d'être utilisés.`, 'Recherche', 'ouvrir', { panneau: 'recherche' });
  if ((m.opinion ?? 60) < 42) dit('face-frown', 'La population gronde', 'Sous 40, les grèves commencent. Regardez ce qui pèse sur l\'opinion.', 'Mon pays', 'ouvrir', { panneau: 'pays' });
  (st.missions || []).forEach((x, k) => { if (!x.recue && progresMission(m, x) >= 1) dit('gift', 'Mission accomplie', 'Une prime vous attend.', 'Recevoir', 'mission_prime', { k }); });
  const r = S.diplo?.resolution;
  if (r && !r.votes[m.id]) dit('check-to-slot', 'Le Conseil mondial vote', `« ${resDef(S, r.genre)?.nom || ''} » : votre voix compte.`, 'Voter', 'ouvrir_onglet', { panneau: 'diplomatie', cle: 'ongletDiplo', onglet: 'conseil' });
  if (b.travail < 0.9) dit('users', 'Il manque des ouvriers', `Seulement ${Math.round(b.travail * 100)} % des postes sont pourvus : construisez des villes, ou baissez la TVA.`, 'Population', 'ouvrir', { panneau: 'population' });
  if (m.res[2] >= b.stock * 0.98) dit('warehouse', 'Entrepôts pleins', 'Vos mines travaillent pour rien. Vendez des minerais ou construisez un entrepôt.', 'Marché', 'ouvrir', { panneau: 'marche' });
  if ((st.politiques || []).length < (ch.emplacements || 1) && m.influence >= (S.defs.strategie?.cout_politique || 25)) dit('landmark', 'Un emplacement de politique est libre', 'Choisissez un cap pour le pays.', 'Politiques', 'ouvrir_onglet', { panneau: 'strategie', cle: 'ongletStrat', onglet: 'politiques' });
  if (!st.ambition) dit('chess-king', 'Quelle est votre ambition ?', 'Une ambition donne des bonus permanents, palier après palier.', 'Choisir', 'ouvrir_onglet', { panneau: 'strategie', cle: 'ongletStrat', onglet: 'ambition' });
  const autres = [...S.pays.values()].filter(p => p.id !== m.id && !p.elimine);
  const miens = accordsDe(S, m.id);
  if (miens.length < (m.accords_max || 2) && autres.length > miens.length) dit('handshake', 'Commerce : une place libre', `${miens.length} accord${miens.length > 1 ? 's' : ''} sur ${m.accords_max || 2} : chaque accord rapporte des crédits aux deux pays.`, 'Commerce', 'ouvrir_onglet', { panneau: 'diplomatie', cle: 'ongletDiplo', onglet: 'commerce' });
  if (m.res[0] > Math.max(5000, b.prod[0] * 240)) dit('sack-dollar', 'Votre argent dort', 'Plus de 4 heures de recettes en caisse : construisez, recherchez, ou lancez un grand projet.', 'Grands projets', 'ouvrir_onglet', { panneau: 'diplomatie', cle: 'ongletDiplo', onglet: 'projets' });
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
    return `<li class="${x.recue ? 'fait' : p >= 1 ? 'actuel' : ''}">${ico(x.recue ? 'circle-check' : t.ico)}<span>${esc(t.nom)}</span>${x.recue ? '' : p >= 1 ? `<button class="wf-btn petit" data-act="mission_prime" data-k="${k}">Prime</button>` : `<small>${Math.floor(p * 100)} %</small>`}</li>`;
  }).join('');
}
function blocMissions(S) {
  const m = S.moi, st = m.strat || {};
  const minuit = (st.jour + 1) * 86400 - maintenant();
  const faites = (st.missions || []).filter(x => x.recue).length;
  return `${titre('Missions du jour', 'bullseye', `<small>${faites}/3 · nouvelles dans ${duree(Math.ceil(minuit / 60) * 60)}</small>`)}
  <div class="wf-liste">${(st.missions || []).map((x, k) => {
    const t = texteMission(S, x), p = progresMission(m, x);
    const n = Math.min(x.cible, (st.compteurs?.[x.genre] || 0) - x.depart);
    return `<div class="wf-ligne ${x.recue ? 'faite' : ''}"><span class="wf-ligne-ic">${ico(x.recue ? 'circle-check' : t.ico)}</span><div class="wf-ligne-corps">
      <div class="wf-ligne-titre">${esc(t.nom)}</div><div class="wf-ligne-sous">${x.recue ? 'Prime reçue' : `${fmt(Math.floor(n))} / ${fmt(x.cible)} · ${esc(t.aide)}`}</div>${x.recue ? '' : barre(p)}</div>
      ${x.recue ? '' : p >= 1 ? `<button class="wf-btn petit" data-act="mission_prime" data-k="${k}">${ico('gift')} Prime</button>`
        : !st.mission_changee ? `<button class="wf-btn-ic" data-act="mission_changer" data-k="${k}" title="Changer cette mission (une fois par jour)">${ico('rotate')}</button>` : ''}</div>`;
  }).join('')}</div>
  <div class="wf-note">Prime de chaque mission : ${effetsTexte(m.choix?.prime || [])} Les trois dans la journée : ${effetsTexte(m.choix?.prime_jour || [])}</div>`;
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
      ${c.effets.length ? effetsTexte(c.effets) : '<small>Aucun effet</small>'}
      ${c.risque ? `<small class="wf-dec-risque">${ico('dice')} ${c.risque.p} % de risque d'échec${c.risque.effets.length ? '' : ' (rien ne se passe)'}</small>${c.risque.effets.length ? effetsTexte(c.risque.effets) : ''}` : ''}
      ${c.prix > m.res[0] ? '<small class="neg">Pas assez de crédits</small>' : ''}</button>`).join('')}</div>
    <p class="wf-note">${ico('clock')} Sans réponse dans ${duree(Math.ceil((d.limite - maintenant()) / 60) * 60)}, ce sera « ${esc(d.choix[d.defaut].nom)} ».</p>`;
}

// ══════════════════════════════════════════════════════════════════
// Panneau Strategie
// ══════════════════════════════════════════════════════════════════
export function panneauStrategie(S) {
  const m = S.moi;
  if (!m || !m.strat) return vide('Fondez d\'abord votre nation.', 'flag');
  const def = S.defs.strategie, st = m.strat, ch = m.choix || {};
  const haut = onglets(S, 'ongletStrat', [['cap', 'Aujourd\'hui', 'compass'], ['politiques', 'Politiques', 'landmark', `${(st.politiques || []).length}/${ch.emplacements || 1}`], ['ambition', 'Ambition', 'chess-king'], ['medailles', 'Médailles', 'medal', `${(st.medailles || []).length}/${def.medailles.length}`]]);
  const o = S.ongletStrat || 'cap';
  if (o === 'politiques') return haut + blocPolitiques(S);
  if (o === 'ambition') return haut + blocAmbition(S);
  if (o === 'medailles') {
    return `${haut}<p class="wf-note">Chaque médaille donne 10 d'influence, et tout le monde la voit sur la fiche de votre pays.</p>
      <div class="wf-medailles">${def.medailles.map(d => { const a = (st.medailles || []).includes(d.id); return `<div class="wf-med ${a ? 'eue' : ''}">${ico(d.icone)}<b>${esc(d.nom)}</b><small>${esc(d.desc)}</small></div>`; }).join('')}</div>`;
  }
  const c = conseils(S).filter(x => x.act !== 'decision_voir' && x.act !== 'mission_prime').slice(0, 5);
  const enCours = (st.effets || []).filter(e => e.fin > maintenant());
  const mo = m.bilan.mods || {};
  const somme = Object.keys(NOMS_EF).filter(k => k !== 'opinion' && Math.abs(mo[k] || 0) >= 0.001).map(k => [k, mo[k]]);
  return `${haut}
  ${ch.decision ? `${titre(ch.decision.titre, ch.decision.icone, '<small>décision à prendre</small>')}${contenuDecision(S)}` : `<p class="wf-note">${ico('scale-balanced')} Prochaine décision ${st.prochaine_decision > maintenant() ? `dans environ ${duree(Math.ceil((st.prochaine_decision - maintenant()) / 600) * 600)}` : 'très bientôt'}.</p>`}
  ${titre('Votre conseiller', 'user-tie')}
  <div class="wf-liste">${c.map(ligneConseil).join('') || vide('Rien à signaler : le pays est bien tenu.', 'circle-check')}</div>
  ${blocMissions(S)}
  ${titre('Bonus et malus en cours', 'sliders')}
  ${somme.length ? effets(somme) : '<p class="wf-note">Aucun pour l\'instant : adoptez une politique, choisissez une ambition.</p>'}
  ${enCours.length ? `<div class="wf-liste">${enCours.map(e => `<div class="wf-insp-ligne petit">${ico('clock')} ${esc(e.source)} : ${effets([[e.genre, e.v]])} encore ${duree(Math.ceil((e.fin - maintenant()) / 60) * 60)}</div>`).join('')}</div>` : ''}`;
}

function blocPolitiques(S) {
  const m = S.moi, def = S.defs.strategie, st = m.strat, max = m.choix?.emplacements || 1;
  const suivant = def.paliers_politiques[max - 1];
  return `<p class="wf-note">Une seule politique par domaine, <b>${max} emplacement${max > 1 ? 's' : ''}</b> pour l'instant${suivant ? ` (le suivant à ${suivant} technologies, vous en avez ${m.techs.length})` : ''}. Adopter coûte ${def.cout_politique} d'influence et fige le domaine ${def.delai_politique / 3600} h.</p>
  ${def.domaines.map(([dom, nom, ic]) => {
    const reste = (st.delais?.[dom] || 0) - maintenant();
    return `${titre(nom, ic, reste > 0 ? `<small>figé encore ${duree(Math.ceil(reste / 60) * 60)}</small>` : '')}
    <div class="wf-pols">${def.politiques.filter(p => p.domaine === dom).map(p => {
      const actif = (st.politiques || []).includes(p.id);
      return `<div class="wf-pol ${actif ? 'actif' : ''}"><div class="wf-pol-tete">${ico(p.icone)}<b>${esc(p.nom)}</b>
        <button class="wf-btn petit ${actif ? 'secondaire' : ''}" data-act="politique" data-id="${p.id}" ${!actif && (reste > 0 || m.influence < def.cout_politique) ? 'disabled' : ''}>${actif ? 'Abandonner' : 'Adopter'}</button></div>
        <p>${esc(p.desc)}</p>${effets(p.effets)}</div>`;
    }).join('')}</div>`;
  }).join('')}`;
}

function blocAmbition(S) {
  const m = S.moi, def = S.defs.strategie, st = m.strat;
  const reste = (st.ambition_delai || 0) - maintenant();
  return `<p class="wf-note">Une seule ambition compte à la fois : ses bonus grandissent à chacun des trois paliers et restent tant que vous la gardez. On peut en changer tous les 3 jours, les paliers déjà atteints ne sont pas perdus.${reste > 0 ? ` <b>Prochain changement dans ${duree(Math.ceil(reste / 60) * 60)}.</b>` : ''}</p>
  <div class="wf-pols">${def.ambitions.map(a => {
    const x = (m.choix?.ambitions || []).find(k => k.id === a.id) || { v: 0, seuils: a.seuils };
    const n = st.paliers?.[a.id] || 0, actif = st.ambition === a.id;
    const but = x.seuils[Math.min(2, n)];
    return `<div class="wf-pol ${actif ? 'actif' : ''}"><div class="wf-pol-tete">${ico(a.icone)}<b>${esc(a.nom)}</b><span class="wf-paliers">${[1, 2, 3].map(k => `<i class="${n >= k ? 'ok' : ''}"></i>`).join('')}</span>
      ${actif ? '<span class="wf-puce accent">Votre ambition</span>' : `<button class="wf-btn petit" data-act="ambition" data-id="${a.id}" ${reste > 0 ? 'disabled' : ''}>Choisir</button>`}</div>
      <p>${esc(a.desc)}</p>
      <div class="wf-ligne-sous">${n >= 3 ? 'Les trois paliers sont atteints.' : `Palier ${n + 1} : ${fmt(Math.floor(x.v))} / ${fmt(but)} ${esc(a.mesure)}`}</div>${barre(n >= 3 ? 1 : x.v / Math.max(1e-9, but))}
      <div class="wf-ligne-sous">Par palier : ${effets(a.bonus)}</div></div>`;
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
  if (s != null) return `<span class="wf-puce">${ico('link')} Vassal de ${esc(S.pays.get(s)?.nom || '?')}</span>`;
  return v.length ? `<span class="wf-puce accent">${ico('crown')} Suzerain de ${v.length} pays</span>` : '';
}

/** Ce que propose l'autre pays, vu par celui qui recoit. */
export function texteProposition(x) {
  const n = fmt(x.montant || 0);
  if (x.genre === 'alliance') return 'vous propose une alliance';
  if (x.genre === 'pna') return 'vous propose un pacte de non-agression';
  if (x.genre === 'commerce') return 'vous propose un accord commercial';
  return { paie: `vous propose la paix et vous verse ${n} crédits`, exige: `accepte la paix contre ${n} crédits`, rend: 'vous propose la paix et vous rend vos provinces', recupere: 'accepte la paix si vous lui rendez ses provinces', vassalise: 'accepte la paix si vous capitulez et devenez son vassal', soumet: 'capitule et propose de devenir votre vassal' }[x.clause] || 'vous propose la paix';
}

export function panneauDiplomatie(S) {
  const m = S.moi;
  if (!m) return vide('Fondez d\'abord votre nation.', 'flag');
  const guerres = [...S.pays.values()].filter(p => !p.elimine && S.relations[p.id]?.etat === 'guerre');
  const recues = S.propositions.filter(x => x.a === m.id);
  const haut = onglets(S, 'ongletDiplo', [['nations', 'Nations', 'earth-europe', recues.length || ''], ['commerce', 'Commerce', 'handshake', accordsDe(S, m.id).length || ''], ['conseil', 'Conseil mondial', 'building-columns', S.diplo?.resolution ? '1' : ''], ['guerres', 'Guerres', 'burst', guerres.length || ''], ['vassaux', 'Vassaux', 'crown', vassauxDe(S, m.id).length || ''], ['projets', 'Grands projets', 'monument']]);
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
  return `<p class="wf-note">Un accord commercial rapporte des crédits aux <b>deux</b> pays, chaque minute, selon la taille de leurs économies (25 % de plus entre alliés). La guerre ou un embargo y met fin.</p>
  ${titre('Vos accords', 'handshake', `<small>${miens.length} sur ${max} · ${signe(b.commerce || 0)} crédits/min</small>`)}
  <div class="wf-liste">${miens.map(id => { const p = S.pays.get(id); return `<div class="wf-ligne">${drapeau(p, 30)}<div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(p?.nom)}</div><div class="wf-ligne-sous">${signe(revenu[id] || 0)} crédits par minute</div></div>
    <button class="wf-btn petit secondaire" data-act="accord_rompre" data-pays="${id}" title="Coûte 5 d'influence">Rompre</button></div>`; }).join('') || vide('Aucun accord pour l\'instant. Proposez-en un ci-dessous.', 'handshake')}</div>
  ${subis.length ? `<div class="wf-avert">${ico('ban')} Embargo de ${subis.map(e => esc(S.pays.get(e.de)?.nom || '?')).join(', ')} : −${Math.min(20, subis.length * 4)} % de crédits.</div>` : ''}
  ${titre('Partenaires possibles', 'scale-balanced')}
  <div class="wf-liste">${autres.map(p => {
    const guerre = S.relations[p.id]?.etat === 'guerre', emb = embargoContre(S, m.id, p.id), subi = embargoContre(S, p.id, m.id);
    const n = accordsDe(S, p.id).length;
    return `<div class="wf-ligne conseil">${drapeau(p, 30)}<div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(p.nom)}</div><div class="wf-ligne-sous">${guerre ? 'En guerre avec vous' : emb ? 'Sous votre embargo' : subi ? 'Vous impose un embargo' : `${n} accord${n > 1 ? 's' : ''} commercia${n > 1 ? 'ux' : 'l'}`}</div></div>
      ${!guerre && !emb && !subi ? `<button class="wf-btn petit" data-act="proposer" data-pays="${p.id}" data-genre="commerce" ${envoye(p.id) || miens.length >= max ? 'disabled' : ''}>${envoye(p.id) ? 'Proposé' : 'Proposer'}</button>` : ''}
      ${allies(S, m, p) ? '' : `<button class="wf-btn petit ${emb ? '' : 'danger'}" data-act="embargo" data-pays="${p.id}">${emb ? 'Lever l\'embargo' : 'Embargo'}</button>`}</div>`;
  }).join('') || vide('Aucune autre nation pour commercer.', 'earth-europe')}</div>
  <p class="wf-note">${ico('ban')} Embargo : 25 d'influence. Le pays visé perd 4 % de ses crédits (20 % au plus si plusieurs s'y mettent), vous 1 %.${imposes.length ? ` Vous en imposez ${imposes.length}.` : ''}</p>`;
}

function blocConseil(S) {
  const m = S.moi, def = S.defs.conseil, d = S.diplo || {}, r = d.resolution;
  const lois = (d.lois || []).filter(l => l.fin > maintenant());
  let vote = vide('Aucun vote en cours. Proposez une résolution ci-dessous.', 'check-to-slot');
  if (r) {
    const x = resDef(S, r.genre);
    const v = Object.entries(r.votes);
    const pour = v.filter(([, k]) => k[0]).reduce((a, [, k]) => a + k[1], 0), contre = v.filter(([, k]) => !k[0]).reduce((a, [, k]) => a + k[1], 0);
    const mien = r.votes[m.id];
    vote = `<div class="wf-pol actif"><div class="wf-pol-tete">${ico(x?.icone)}<b>${esc(x?.nom)}${r.cible != null ? ` : ${esc(S.pays.get(r.cible)?.nom || '?')}` : ''}</b></div>
      <p>${esc(x?.desc)}</p>
      <div class="wf-ligne-sous">Proposée par ${esc(S.pays.get(r.auteur)?.nom || '?')} · fin du vote dans ${duree(Math.ceil((r.fin - maintenant()) / 60) * 60)}</div>
      <div class="wf-vote"><div style="width:${pour + contre ? pour / (pour + contre) * 100 : 50}%"></div></div>
      <div class="wf-vote-txt"><span class="pos">${pour} voix pour</span><span class="neg">${contre} voix contre</span></div>
      <div class="wf-boutons"><button class="wf-btn ${mien?.[0] === true ? '' : 'secondaire'}" data-act="voter" data-pour="1">${ico('check')} Pour</button>
      <button class="wf-btn ${mien?.[0] === false ? 'danger' : 'secondaire'}" data-act="voter" data-pour="0">${ico('xmark')} Contre</button></div></div>`;
  }
  const cibles = [...S.pays.values()].filter(p => !p.elimine);
  return `<p class="wf-note">Une seule résolution à la fois, 24 h de vote, au moins deux votants. Vous avez <b>${m.voix || 1} voix</b> : une pour chacun, plus les ambassades, l'influence et le Siège international.</p>
  ${titre('Vote en cours', 'check-to-slot')}${vote}
  ${lois.length ? titre('En vigueur', 'gavel') + `<div class="wf-liste">${lois.map(l => { const x = resDef(S, l.genre); return `<div class="wf-ligne"><span class="wf-ligne-ic">${ico(x?.icone)}</span><div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(x?.nom)}${l.cible != null ? ` : ${esc(S.pays.get(l.cible)?.nom || '?')}` : ''}</div><div class="wf-ligne-sous">${esc(x?.desc)} Encore ${duree(Math.ceil((l.fin - maintenant()) / 60) * 60)}.</div></div></div>`; }).join('')}</div>` : ''}
  ${titre('Proposer une résolution', 'file-contract', `<small>${def.cout_resolution} d'influence</small>`)}
  <div class="wf-liste">${def.resolutions.map(x => `<div class="wf-ligne conseil"><span class="wf-ligne-ic">${ico(x.icone)}</span><div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(x.nom)} <small>${x.jours} jours</small></div><div class="wf-ligne-sous">${esc(x.desc)}</div>
    ${x.cible ? `<select id="res-${x.id}" data-garder class="wf-qte large">${cibles.filter(p => x.id !== 'sanctions' || p.id !== m.id).map(p => `<option value="${p.id}">${esc(p.nom)}</option>`).join('')}</select>` : ''}</div>
    <button class="wf-btn petit" data-act="resolution" data-id="${x.id}" ${x.cible ? `data-champ="res-${x.id}"` : ''} ${r || m.influence < def.cout_resolution ? 'disabled' : ''}>Proposer</button></div>`).join('')}</div>`;
}

function blocGuerres(S, guerres) {
  const m = S.moi;
  return `<p class="wf-note">Une guerre qui dure plus de deux jours use le moral des deux camps. La paix peut avoir un prix : réparations ou provinces rendues. Elle est suivie d'une trêve de 24 h.</p>
  <div class="wf-liste">${guerres.map(p => {
    const r = S.relations[p.id], [moi, lui] = r.prises || [0, 0];
    const jours = (maintenant() - r.depuis) / 86400;
    const envoyee = S.propositions.find(x => x.de === m.id && x.a === p.id && x.genre === 'paix');
    const recue = S.propositions.find(x => x.a === m.id && x.de === p.id && x.genre === 'paix');
    return `<div class="wf-pol"><div class="wf-pol-tete">${drapeau(p, 30)}<b>${esc(p.nom)}</b><small>${jours < 1 ? 'depuis aujourd\'hui' : `depuis ${Math.floor(jours)} jour${jours >= 2 ? 's' : ''}`}</small></div>
      <div class="wf-vote"><div style="width:${moi + lui ? moi / (moi + lui) * 100 : 50}%"></div></div>
      <div class="wf-vote-txt"><span class="pos">${fmt(moi)} provinces prises</span><span class="neg">${fmt(lui)} perdues</span></div>
      ${recue ? `<div class="wf-ligne-sous">${ico('envelope')} ${esc(p.nom)} ${texteProposition(recue)}.</div>` : ''}
      <div class="wf-boutons">${recue ? `<button class="wf-btn petit" data-act="repondre" data-pays="${p.id}" data-genre="paix" data-accepte="1">Accepter</button>` : ''}
      <button class="wf-btn petit ${recue ? 'secondaire' : ''}" data-act="paix_form" data-pays="${p.id}">${ico('dove')} ${envoyee ? 'Changer votre offre' : 'Proposer la paix'}</button>
      <button class="wf-btn petit secondaire" data-act="voir" data-case="${p.capitale}">${ico('location-crosshairs')} Voir</button></div>${ligneBlocus(S, p)}</div>`;
  }).join('') || vide('Vous n\'êtes en guerre avec personne.', 'dove')}</div>${autresBlocus(S)}`;
}

function blocVassaux(S) {
  const m = S.moi, s = suzerainDe(S, m.id), v = vassauxDe(S, m.id);
  const lien = l => { const p = S.pays.get(l.vassal), par = S.pays.get(l.suzerain); return `<div class="wf-ligne">${drapeau(p, 30)}<div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(p?.nom)}</div><div class="wf-ligne-sous">Vassal de ${esc(par?.nom || '?')}</div></div></div>`; };
  const mien = (S.diplo?.vassaux || []).find(l => l.vassal === m.id);
  const attente = mien ? mien.depuis + 86400 - maintenant() : 0;
  const autres = (S.diplo?.vassaux || []).filter(l => l.vassal !== m.id && l.suzerain !== m.id);
  const moi = s == null ? '' : `${titre('Votre suzerain', 'link')}
    <div class="wf-pol"><div class="wf-pol-tete">${drapeau(S.pays.get(s), 30)}<b>${esc(S.pays.get(s)?.nom || '?')}</b></div>
      <p>Vous lui versez ${fmt(-(m.bilan.tribut || 0), 1)} crédits par minute. Il vous défend et vous le suivez dans ses guerres.</p>
      <div class="wf-boutons"><button class="wf-btn petit" data-act="vassal_racheter" ${m.res[0] < m.rancon ? 'disabled' : ''}>${ico('coins')} Racheter ma liberté : ${fmt(m.rancon || 0)} crédits</button>
      <button class="wf-btn petit danger" data-act="vassal_revolte" ${attente > 0 ? 'disabled' : ''}>${ico('burst')} Proclamer l'indépendance</button></div>
      ${attente > 0 ? `<div class="wf-ligne-sous">Révolte possible dans ${duree(Math.ceil(attente / 60) * 60)}.</div>` : ''}</div>`;
  return `<p class="wf-note">Une guerre peut finir par une <b>capitulation</b>, toujours choisie par le perdant. Le vassal garde son pays, verse 10 % de ses crédits à son suzerain, le suit en guerre et est défendu par lui. Il ne déclare plus de guerre. Il redevient libre en payant une rançon, ou en se révoltant : la guerre reprend.</p>
  ${moi}
  ${s != null ? '' : `${titre('Vos vassaux', 'crown', v.length ? `<small>${signe(m.bilan.tribut || 0)} crédits/min</small>` : '')}
  <div class="wf-liste">${v.map(l => { const p = S.pays.get(l.vassal); return `<div class="wf-ligne">${drapeau(p, 30)}<div class="wf-ligne-corps"><div class="wf-ligne-titre">${esc(p?.nom)}</div><div class="wf-ligne-sous">${p?.cases ?? 0} provinces</div></div>
    <button class="wf-btn petit secondaire" data-act="vassal_liberer" data-pays="${l.vassal}">Libérer</button></div>`; }).join('') || vide('Aucun vassal. En guerre, proposez à l\'ennemi de capituler dans votre offre de paix.', 'crown')}</div>`}
  ${autres.length ? titre('Ailleurs dans le monde', 'earth-europe') + `<div class="wf-liste">${autres.map(lien).join('')}</div>` : ''}`;
}

function blocProjets(S) {
  const m = S.moi, def = S.defs.conseil, d = S.diplo || {};
  const mien = (d.chantiers || []).find(c => c.pays === m.id);
  return `<p class="wf-note">Un seul exemplaire de chaque projet <b>au monde</b>. Le premier qui finit gagne ses bonus pour toujours… ou jusqu'à ce qu'on prenne sa capitale. Les autres récupèrent 70 % de leurs dépenses. Un seul chantier à la fois.</p>
  <div class="wf-pols">${def.projets.map(p => {
    const proprio = d.projets?.[p.id], course = (d.chantiers || []).filter(c => c.projet === p.id).sort((a, b) => b.p - a.p);
    const moi = course.find(c => c.pays === m.id);
    const sansTech = p.tech && !m.techs.includes(p.tech);
    const nomT = p.tech ? S.defs.techs.find(t => t.id === p.tech)?.nom : '';
    const temps = moi ? Math.min(1, (maintenant() - moi.debut) / (p.jours * 86400)) : 0;
    return `<div class="wf-pol ${proprio === m.id ? 'actif' : ''}"><div class="wf-pol-tete">${ico(p.icone)}<b>${esc(p.nom)}</b>
      ${proprio != null ? `<span class="wf-puce ${proprio === m.id ? 'accent' : ''}">${proprio === m.id ? 'À vous' : esc(S.pays.get(proprio)?.nom || '?')}</span>` : ''}</div>
      <p>${esc(p.desc)}</p>${effets(p.effets)}
      ${proprio != null ? '' : `<div class="wf-ligne-sous">${fmt(p.credits)} crédits · ${fmt(p.minerais)} minerais · ${p.jours} jours au moins</div>
      ${moi ? `<div class="wf-proj-l"><span>Crédits ${fmt(moi.credits)}</span>${barre(moi.credits / p.credits)}</div><div class="wf-proj-l"><span>Minerais ${fmt(moi.minerais)}</span>${barre(moi.minerais / p.minerais)}</div><div class="wf-proj-l"><span>Travaux ${Math.floor(temps * 100)} %</span>${barre(temps)}</div>` : ''}
      ${course.filter(c => c.pays !== m.id).map(c => `<div class="wf-ligne-sous">${ico('flag-checkered')} ${esc(S.pays.get(c.pays)?.nom || '?')} en est à ${Math.floor(c.p * 100)} %</div>`).join('')}
      ${sansTech ? `<div class="wf-raison">Technologie : ${esc(nomT)}</div>` : mien && !moi ? '' : `<div class="wf-boutons">
        ${[[0.1, '10 %'], [0.5, '50 %'], [1, 'Tout']].map(([f, t]) => `<button class="wf-btn petit ${f === 0.5 ? '' : 'secondaire'}" data-act="projet" data-id="${p.id}" data-part="${f}">${moi ? 'Investir' : 'Lancer avec'} ${t === 'Tout' ? 'tout' : t + ' de vos caisses'}</button>`).join('')}
        ${moi ? `<button class="wf-btn petit danger" data-act="projet_abandonner" data-id="${p.id}">Abandonner</button>` : ''}</div>`}`}</div>`;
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
  const l = [...(amb ? [[amb.icone, 'Ambition : ' + amb.nom]] : []), ...pol.map(x => [x.icone, x.nom]), ...proj.map(x => [x.icone, x.nom])];
  const vassal = puceVassal(S, p);
  return `${vassal ? `<div class="wf-puces">${vassal}</div>` : ''}${l.length ? `<div class="wf-puces">${l.map(([i, t]) => `<span class="wf-puce">${ico(i)}${esc(t)}</span>`).join('')}</div>` : ''}
    ${med.length ? `<div class="wf-med-rang">${med.map(x => `<span title="${esc(x.nom)} : ${esc(x.desc)}">${ico(x.icone)}</span>`).join('')}</div>` : ''}`;
}
