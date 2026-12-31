// ══════════════════════════════════════════════════════════════════
// jeu.js — Client WFront
// Connexion WebSocket, etat local, barre de ressources, inspecteur de
// case, ordres militaires, panneaux, notifications.
// ══════════════════════════════════════════════════════════════════

import { Carte } from './carte.js';
import { ico, esc, fmt, fmtPop, duree, signe, Grille, coutBatiment, contraste, rle, rleTexte, morph } from './util.js';
import { PANNEAUX, fenetreBataille, batailles, apercuPrime, apercuTva, drapeau, cout, nomCase, statutArmee, listeChat, ICONES_EVT, menuCase, menuTroupes, menuDiplomatie, nomObjet, recetteDeTable, actionsRadiales } from './panneaux.js';
import { LANGUE, tr, trProfond, ajouterNom, nomPays, choisirLangue, TACTILE, geste } from './langue.js';
import { nbNavires } from './commandement.js';
import { chargerFiche } from './gazette.js';
import { ambiance, reglerSons, son, sonEffet } from './sons.js';
import { suzerainDe, conseils, contenuDecision, missionsCourtes, texteProposition } from './strategie.js';

const $ = s => document.querySelector(s);
const corps = document.body;

const S = {
  defs: null, joueur: null, vitesse: 1, g: null, carte: null,
  moi: null, pays: new Map(), blocs: new Map(), classement: [],
  relations: {}, propositions: [], armees: [], missions: [], missiles: [], attaques: [],
  ratio: (() => { try { return Math.min(1, Math.max(0.05, +localStorage.getItem('wf-ratio') || 0.3)); } catch (e) { return 0.3; } })(),
  evenements: [], chat: [], prix: [], histPrix: [[], [], [], [], [], []],
  selCase: null, selArmee: null, prodCase: null, ordre: null,
  panneau: null, brancheRecherche: 'militaire', categorie: 'global', filtreJournal: 'tout', canal: 'global',
  nonLus: { journal: 0, chat: 0 }, pret: false,
  gazette: null, gazetteNum: 0, fiche: null, ami: null,
};
window.WF = S; // pratique pour le debogage depuis la console

// ══════════════════════════════════════════════════════════════════
// Connexion
// ══════════════════════════════════════════════════════════════════
let ws = null, reqId = 0, echecs = 0, dejaInit = false;
const attente = new Map();

function connecter() {
  // Chemin relatif a la page : fonctionne a la racine comme derriere
  // un prefixe de reverse proxy (ex. https://vex.exemple/wfront/).
  const base = location.pathname.replace(/[^/]*$/, '');
  const url = (location.protocol === 'https:' ? 'wss://' : 'ws://') + location.host + base + 'ws';
  ws = new WebSocket(url);
  ws.onopen = () => { echecs = 0; etatConnexion(true); };
  ws.onmessage = ev => {
    let m;
    try { m = JSON.parse(ev.data); } catch { return; }
    if (m.t === 'init') recevoirInit(m);
    else if (m.t === 'etat') recevoirEtat(m);
    else if (m.t === 'reponse') {
      const r = attente.get(m.req);
      attente.delete(m.req);
      if (m.msg) m.msg = tr(m.msg);
      if (r) r(m);
    }
  };
  ws.onclose = () => {
    etatConnexion(false);
    echecs++;
    if (echecs >= 3) verifierSession();
    setTimeout(connecter, Math.min(8000, 1000 * echecs));
  };
}

async function verifierSession() {
  try {
    const r = await fetch('jeu', { redirect: 'manual', cache: 'no-store' });
    if (r.type === 'opaqueredirect' || r.status === 302 || r.status === 303) {
      modale(`<div class="wf-modale-tete">${ico('user-clock')}<h2>Session VEX expirée</h2></div>
        <p>Votre session VEX a expiré (elle dure une heure). Reconnectez-vous à VEX puis revenez ici : votre nation vous attend.</p>
        <div class="wf-boutons fin"><a class="wf-btn" href="${esc(corps.dataset.connexion)}">${ico('right-to-bracket')} Se reconnecter</a></div>`, { fermable: false });
    }
  } catch { /* serveur injoignable : on reessaie */ }
}

function etatConnexion(ok) {
  $('#wf-connexion').classList.toggle('ko', !ok);
  $('#wf-connexion').title = ok ? 'Connecté au serveur' : 'Connexion perdue — reconnexion…';
  $('#wf-hors-ligne').hidden = ok || !dejaInit;
}

function envoyer(action, params = {}) {
  return new Promise(ok => {
    if (!ws || ws.readyState !== 1) { toast('Connexion au serveur perdue.', 'err'); ok({ ok: false }); return; }
    const req = ++reqId;
    attente.set(req, ok);
    ws.send(JSON.stringify({ action, req, ...params }));
    setTimeout(() => { if (attente.has(req)) { attente.delete(req); ok({ ok: false, msg: 'Pas de réponse du serveur.' }); } }, 10000);
  });
}

async function agir(action, params = {}, silencieux = false) {
  const r = await envoyer(action, params);
  if (r.msg && (!silencieux || !r.ok)) toast(r.msg, r.ok ? 'ok' : 'err');
  return r;
}

// ══════════════════════════════════════════════════════════════════
// Reception
// ══════════════════════════════════════════════════════════════════
function recevoirInit(m) {
  // Le serveur parle francais : ses textes passent par le dictionnaire de la page.
  trProfond(m.defs);
  for (const p of m.monde_reel?.pays || []) { const n = nomPays(p.code, p.nom); ajouterNom(p.nom, n); p.nom = n; }
  S.defs = m.defs;
  S.joueur = m.joueur;
  S.vitesse = m.vitesse || 1;
  S.cotes = rleTexte(m.carte.cotes, m.carte.largeur * m.carte.hauteur);
  S.g = new Grille(m.carte.largeur, m.carte.hauteur);
  if (!dejaInit) {
    S.carte = new Carte($('#wf-carte-3d'), m, {
      clic: clicCarte, clicDroit: clicDroitCarte, survol: survolCarte,
      flash: () => { const f = $('#wf-flash'); f.classList.remove('go'); void f.offsetWidth; f.classList.add('go'); },
    });
    S.carte.cotes = S.cotes;
    S.carte.vitesseJeu = S.vitesse;
    dejaInit = true;
  } else {
    // Reconnexion : religions et habitants a jour.
    const n = m.carte.largeur * m.carte.hauteur;
    if (m.religions) { S.carte.rel = rle(m.religions, n); S.carte.relSales = true; S.carte.couleursSales = S.carte.labelsSales = true; }
    if (m.habitants) S.carte.habLog = rle(m.habitants, n);
  }
  // Historique de population : le serveur renvoie tout apres un init.
  S.histo = [];
  // Carte du monde : vrais pays jouables (index k -> S.reel.pays[k - 1]).
  S.reel = null;
  if (m.monde_reel && S.carte.regions) {
    const taille = new Array(256).fill(0); // index = numero du pays (0 a 255)
    for (const r of S.carte.regions) taille[r]++;
    const pays = m.monde_reel.pays.map(p => ({ ...p, cases: taille[p.k] }));
    S.reel = { pays, parK: new Map(pays.map(p => [p.k, p])), regions: S.carte.regions };
  }
  $('#wf-chargement').classList.add('fini');
  construireMenu();
  invite();
}

/** Textes du serveur contenus dans un etat (jamais ceux ecrits par les joueurs). */
function traduireEtat(e) {
  if (LANGUE === 'fr') return;
  for (const p of e.publics?.pays || []) p.nom = tr(p.nom);
  for (const b of e.publics?.blocs || []) b.nom = tr(b.nom);
  for (const ev of e.evenements || []) ev.texte = tr(ev.texte);
  for (const a of e.armees || []) a.nom = tr(a.nom);
  for (const c of e.chat || []) c.pays = tr(c.pays);
  const m = e.moi;
  if (!m) return;
  m.nom = tr(m.nom);
  trProfond(m.choix);
  for (const x of m.strat?.effets || []) x.source = tr(x.source);
  for (const f of m.opinion_facteurs || []) f[0] = tr(f[0]);
}

function recevoirEtat(e) {
  const premier = !S.pret;
  traduireEtat(e);
  if (e.publics) {
    S.pays = new Map(e.publics.pays.map(p => [p.id, p]));
    S.blocs = new Map(e.publics.blocs.map(b => [b.id, b]));
    S.classement = e.publics.classement;
    S.diplo = e.publics.diplo || {};
    S.semaine = e.publics.semaine || {};
    S.blocus = e.publics.blocus || [];
    nouveauJournal(e.publics.gazette || 0, premier);
    S.carte.majPublics(e.publics);
  }
  const avant = S.moi;
  S.moi = e.moi;
  S.relations = e.relations || {};
  S.propositions = e.propositions || [];
  S.armees = e.armees || [];
  S.missions = e.missions || [];
  S.missiles = e.missiles || [];
  S.attaques = e.attaques || [];
  S.revoltes = e.revoltes || [];
  S.temps = e.temps;
  if (e.histo && e.histo.length) { S.histo = (S.histo || []).concat(e.histo); if (S.histo.length > 400) S.histo.splice(0, S.histo.length - 400); }
  S.cours = e.cours || {};
  if (e.graine != null) {
    if (S.graine != null && e.graine !== S.graine) { location.reload(); return; }
    S.graine = e.graine;
  }
  S.prix = e.prix || S.prix;
  S.prix.forEach((p, i) => { const h = S.histPrix[i]; h.push(p); if (h.length > 90) h.shift(); });
  S.carte.setMoi(S.moi ? S.moi.id : null);
  S.carte.setRelations(S.relations);
  S.carte.majEtat(e);
  if (!premier) for (const f of e.effets || []) sonEffet(f.genre, forceSon(f.case));
  ambiance(Object.values(S.relations).some(r => r.etat === 'guerre'));
  majTroupes();
  surveillerBatailles();
  majBataille();
  majPropositions();
  recuA = performance.now();

  // Evenements
  for (const ev of e.evenements || []) {
    S.evenements.push(ev);
    if (!premier) {
      if (S.panneau !== 'journal') S.nonLus.journal++;
      if (['alerte', 'victoire', 'nucleaire', 'guerre', 'annonce', 'recherche'].includes(ev.genre) || (ev.pays != null && ev.genre === 'construction')) {
        const [ic] = ICONES_EVT[ev.genre] || ['circle-info'];
        toast(ev.texte, ev.genre === 'alerte' || ev.genre === 'nucleaire' || ev.genre === 'guerre' ? 'alerte' : ev.genre === 'victoire' ? 'ok' : 'info', ic, ev.case);
      }
      if (ev.attaque) { notifierAttaque(ev); son('alerte'); }
      else if (ev.pays != null && ['construction', 'recherche', 'victoire'].includes(ev.genre)) son(ev.genre);
    }
  }
  if (S.evenements.length > 400) S.evenements.splice(0, S.evenements.length - 400);
  for (const c of e.chat || []) {
    S.chat.push(c);
    if (!premier && c.auteur !== S.joueur.nom && S.panneau !== 'chat') S.nonLus.chat++;
  }
  if (S.chat.length > 400) S.chat.splice(0, S.chat.length - 400);

  if (S.selArmee != null && !S.armees.some(a => a.id === S.selArmee)) choisirArmee(null);
  S.pret = true;

  majBarre();
  majMenu();
  majInspecteur();
  majAlertes();
  majObjectifs();
  memoriserPassage();
  majPanneau(false);
  if (premier) {
    if (S.moi) {
      S.carte.centrerSur(S.moi.capitale, 30);
      // Joueur deja installe qui n'a jamais vu le tutoriel.
      if (!S.moi.elimine && !tutoFait()) setTimeout(() => lancerTuto(), 1500);
      else if (!S.moi.elimine) setTimeout(rapportAbsence, 900);
    } else if (!sessionStorage.getItem('wf-fondation-vue')) {
      // Pas encore de pays : choix du pays (ou fondation sur carte aleatoire).
      chargerAmi().then(ouvrirFondation);
    }
    const ou = new URLSearchParams(location.search).get('case');
    if (ou && S.moi) S.carte.centrerSur(Math.min(S.g.l * S.g.h - 1, Math.max(0, +ou || 0)), 30);
  }
  if (S.moi && S.moi.elimine && (!avant || !avant.elimine)) ouvrirAneantie();
}

// ══════════════════════════════════════════════════════════════════
// Barre de ressources
// ══════════════════════════════════════════════════════════════════
function majBarre() {
  const b = $('#wf-resbar');
  const m = S.moi;
  if (!m) {
    b.innerHTML = `<div class="wf-res-vide">${ico('earth-europe')} Mode observateur — <button class="wf-lien" data-act="fonder">fondez votre nation</button> pour entrer dans la partie.</div>`;
    return;
  }
  const bl = m.bilan;
  // Credits, puis les minerais du plus courant au plus rare (plus de nourriture).
  const res = [0, 2, 5, 4, 3].map(i => {
    const r = S.defs.ressources[i];
    const net = bl.prod[i] - bl.conso[i];
    // Pas de limite aux credits : seuls les minerais ont un stockage.
    const plein = i !== 0 && m.res[i] >= bl.stock * 0.98;
    return `<div class="wf-res ${net < 0 && m.res[i] < 50 ? 'critique' : ''} ${plein ? 'plein' : ''} ${S.resPop === i ? 'ouvert' : ''}" data-res="${i}" tabindex="0">
      ${ico(r.icone, '', `color:${r.couleur}`)}<span class="wf-res-txt"><span><b>${fmt(m.res[i])}</b><small class="${net >= 0 ? 'pos' : 'neg'}">${signe(net * S.vitesse)}</small></span><em>${esc(r.court || r.nom)}</em></span></div>`;
  }).join('');
  const elecOk = bl.elec_ratio >= 0.999;
  const protection = Math.max(0, m.protection - Date.now() / 1000);
  const enrichi = m.ur_enrichi > 0 || bl.niv?.enrichissement || bl.niv?.centrale_nucleaire
    ? `<div class="wf-res" title="Uranium enrichi : ${fmt(m.ur_enrichi, 1)} (pour les centrales nucléaires)">${ico('flask-vial', '', 'color:#16a34a')}<b>${fmt(m.ur_enrichi)}</b></div>` : '';
  b.innerHTML = `${res}${enrichi}
    <span class="wf-res-sep"></span>
    <div class="wf-res" title="Population : ${fmtPop(m.pop)} / ${fmtPop(bl.pop_cap)}">${ico('people-group')}<b>${fmtPop(m.pop).replace(' hab.', '')}</b></div>
    <div class="wf-res" title="Influence (${signe(bl.influence)}/min)">${ico('handshake')}<b>${fmt(m.influence)}</b></div>
    <div class="wf-res" title="Recherche : ${signe(bl.recherche)} pts/min">${ico('flask')}<b>${signe(bl.recherche * S.vitesse)}</b></div>
    <div class="wf-res ${elecOk ? '' : 'critique'}" title="Électricité : ${fmt(bl.elec_prod)} produits / ${fmt(bl.elec_cons)} consommés">${ico('bolt', '', 'color:#facc15')}<b>${fmt(bl.elec_prod - bl.elec_cons)}</b></div>
    <div class="wf-res" title="Provinces">${ico('map-location-dot')}<b>${bl.cases}</b></div>
    <div class="wf-res" title="Troupes : ${fmt(m.troupes)} / ${fmt(bl.troupes_max)} (clic droit sur une case pour en envoyer)">${ico('person-military-rifle')}<b>${fmt(m.troupes)}</b></div>
    <span class="wf-espace"></span>
    ${protection > 0 ? `<div class="wf-res bleu" title="Aucune nation ne peut vous déclarer la guerre (sauf si vous attaquez)">${ico('shield-halved')}<b>${duree(protection)}</b></div>` : ''}`;
  majPopRes();
}

// ── Detail d'une ressource au survol (ou au toucher) ──────────────
// Batiments qui produisent chaque ressource (index des ressources).
const PRODUCTEURS = { 0: ['capitale', 'ville', 'usine', 'puits_petrole', 'banque'], 2: ['capitale', 'mine', 'carriere'], 3: ['foreuse', 'carriere'], 4: ['mine_uranium', 'carriere'], 5: ['extracteur_tr', 'carriere'] };
function majPopRes() {
  let pop = document.getElementById('wf-res-pop');
  const i = S.resPop;
  const el = i != null ? document.querySelector(`#wf-resbar [data-res="${i}"]`) : null;
  if (!el || !S.moi) { if (pop) pop.hidden = true; return; }
  if (!pop) { pop = document.createElement('div'); pop.id = 'wf-res-pop'; pop.className = 'wf-res-pop'; document.body.appendChild(pop); }
  const r = S.defs.ressources[i], m = S.moi, bl = m.bilan;
  const cap = i === 0 ? Infinity : bl.stock;
  const net = bl.prod[i] - bl.conso[i];
  const prod = (PRODUCTEURS[i] || []).filter(b => bl.niv?.[b]).map(b => {
    const d = S.defs.batiments.find(x => x.id === b);
    return d ? `<span>${ico(d.icone)} ${esc(d.nom)} <b>${bl.niv[b]}</b></span>` : '';
  }).join('');
  const prix = r.prix_base > 0 && S.prix?.[i] ? `<div class="wf-res-pop-l">${ico('scale-balanced')} Prix au marché : <b>${fmt(S.prix[i], 1)}</b> crédits</div>` : '';
  pop.innerHTML = `<div class="wf-res-pop-tete">${ico(r.icone, 'grand')}<div><b>${esc(r.nom)}</b><small>${i === 0 ? `${fmt(m.res[i])} en caisse · sans limite` : `${fmt(m.res[i])} / ${fmt(cap)} en stock`}</small></div></div>
    ${i === 0 ? '' : `<div class="wf-barre"><div style="width:${Math.min(100, m.res[i] / Math.max(1, cap) * 100).toFixed(1)}%;background:${r.couleur}"></div></div>`}
    <div class="wf-res-pop-chiffres"><span>Production <b class="pos">${signe(bl.prod[i] * S.vitesse)}</b></span><span>Consommation <b class="neg">${bl.conso[i] ? '-' + fmt(bl.conso[i] * S.vitesse, 1) : '0'}</b></span><span>Solde <b class="${net >= 0 ? 'pos' : 'neg'}">${signe(net * S.vitesse)}</b></span><small>par minute</small></div>
    ${r.contenu ? `<div class="wf-res-pop-l"><em>Contient</em>${esc(r.contenu)}</div>` : ''}
    ${r.usage ? `<div class="wf-res-pop-l"><em>Sert à</em>${esc(r.usage)}</div>` : ''}
    ${prod ? `<div class="wf-res-pop-l"><em>Vos producteurs</em><div class="wf-res-pop-bats">${prod}</div></div>` : ''}
    ${prix}`;
  pop.hidden = false;
  const b = el.getBoundingClientRect(), w = pop.offsetWidth;
  pop.style.left = Math.max(8, Math.min(innerWidth - w - 8, b.left + b.width / 2 - w / 2)) + 'px';
  pop.style.top = (b.bottom + 6) + 'px';
}
$('#wf-resbar').addEventListener('mouseover', e => {
  const r = e.target.closest('[data-res]');
  const i = r ? +r.dataset.res : null;
  if (i !== S.resPop) { S.resPop = i; majPopRes(); }
});
$('#wf-resbar').addEventListener('mouseleave', () => { S.resPop = null; majPopRes(); });
// Ecran tactile : un toucher ouvre ou ferme le detail.
$('#wf-resbar').addEventListener('click', e => {
  const r = e.target.closest('[data-res]');
  if (!r) return;
  S.resPop = S.resPop === +r.dataset.res ? null : +r.dataset.res;
  majPopRes();
});
document.addEventListener('pointerdown', e => {
  if (S.resPop != null && !e.target.closest('#wf-resbar') && !e.target.closest('#wf-res-pop')) { S.resPop = null; majPopRes(); }
});

// ══════════════════════════════════════════════════════════════════
// Menu lateral
// ══════════════════════════════════════════════════════════════════
const MENU = [
  // Construire : clic gauche sur une case. Diplomatie : clic sur un pays.
  // Recherche : plans au marché. Journal : notifications.
  ['carte', 'Carte du monde', 'earth-europe'], ['pays', 'Mon pays', 'landmark-flag'], ['strategie', 'Stratégie', 'chess'], ['population', 'Population', 'people-group'], ['recherche', 'Recherche', 'flask'], ['fabrication', 'Usines', 'industry'],
  ['armee', 'Armée', 'person-military-rifle'], ['diplomatie', 'Diplomatie', 'building-columns'], ['blocs', 'Alliances', 'handshake'], ['marche', 'Marché', 'store'],
  ['classement', 'Classement', 'trophy'], ['gazette', 'Le Front', 'newspaper'], ['chat', 'Messages', 'comments'], ['aide', 'Guide', 'book-open'],
  ['parametres', 'Paramètres', 'gear'],
];

function construireMenu() {
  const admin = S.joueur.admin;
  $('#wf-menu').innerHTML = `<a href="#" class="nav-sidebar-item-7844 wf-menu-replier" data-act="reduire_menu" title="Réduire / agrandir le menu (H : masquer toute l'interface)">${ico('bars', 'sidebar-ico')}<span>Réduire le menu</span></a>` + MENU.map(([id, nom, ic], k) => `
    <a href="#" class="nav-sidebar-item-7844 wf-menu-item" data-act="ouvrir" data-panneau="${id}" title="${nom} (${k < 9 ? k + 1 : ''})">
      ${ico(ic, 'sidebar-ico')}<span>${nom}</span><span class="wf-badge" data-badge="${id}" hidden></span></a>`).join('')
    + (admin ? `<div class="nav-sidebar-divider-7844"></div><a href="#" class="nav-sidebar-item-7844 admin-item wf-menu-item" data-act="ouvrir" data-panneau="admin">${ico('shield-halved', 'sidebar-ico')}<span>Administration</span></a>` : '');
  majMenu();
}

function majMenu() {
  document.querySelectorAll('.wf-menu-item').forEach(a => a.classList.toggle('active', a.dataset.panneau === (S.panneau || 'carte')));
  const badge = (id, n) => { const b = document.querySelector(`[data-badge="${id}"]`); if (b) { b.hidden = !n; b.textContent = n > 99 ? '99+' : n; } };
  badge('journal', S.nonLus.journal);
  badge('chat', S.nonLus.chat);
  badge('gazette', S.gazetteNum > (S.params.gazetteLue || 0) ? 1 : 0);
  const props = S.moi ? S.propositions.filter(p => p.a === S.moi.id).length : 0;
  badge('diplomatie', props + (S.moi && S.diplo?.resolution && !S.diplo.resolution.votes[S.moi.id] ? 1 : 0));
  badge('strategie', S.moi ? conseils(S).filter(c => c.act === 'decision_voir' || c.act === 'mission_prime').length : 0);
  const bloc = S.moi?.bloc != null ? S.blocs.get(S.moi.bloc) : null;
  badge('blocs', bloc && bloc.chef === S.moi.id ? bloc.candidats.length : (S.moi ? [...S.blocs.values()].filter(b => b.invites.includes(S.moi.id)).length : 0));
  const m = S.moi;
  $('#wf-nation').innerHTML = m
    ? `${drapeau(m, 42)}<div><b>${esc(m.nom)}</b><small>${esc(S.defs.specialisations.find(s => s.id === m.spe)?.nom || '')}</small></div>`
    : `<button class="wf-btn plein" data-act="fonder">${ico('flag')} Fonder ma nation</button>`;
}

// ══════════════════════════════════════════════════════════════════
// Panneaux
// ══════════════════════════════════════════════════════════════════
function ouvrirPanneau(id, opts = {}) {
  if (id === 'carte' || (id === S.panneau && !opts.garder)) {
    S.panneau = null;
    corps.classList.remove('wf-panneau-ouvert');
  } else {
    S.panneau = id;
    corps.classList.toggle('wf-panneau-large', id === 'fabrication' || id === 'recherche');
    if (id === 'journal') S.nonLus.journal = 0;
    if (id === 'gazette') { S.gazettePage = 0; S.params.gazetteLue = S.gazetteNum; sauverParams(); chargerGazette(); }
    if (id === 'chat') { S.nonLus.chat = 0; if (opts.canal) S.canal = opts.canal; }
    corps.classList.add('wf-panneau-ouvert');
    const p = PANNEAUX[id];
    $('#wf-panneau-titre').innerHTML = `${ico(p.icone)}<span>${esc(p.titre)}</span>`;
    $('#wf-panneau-corps').scrollTop = 0;
  }
  majMenu();
  // Telephone : la barre du bas defile jusqu'a l'entree ouverte.
  if (PETIT_ECRAN.matches) document.querySelector('.wf-menu-item.active')?.scrollIntoView({ block: 'nearest', inline: 'center' });
  majPanneau(true);
}

let dernierRendu = '';
function majPanneau(force) {
  const id = S.panneau;
  if (!id || !S.defs) return;
  const p = PANNEAUX[id];
  const el = $('#wf-panneau-corps');
  if (p.statique && !force) return;
  if (!force && el.contains(document.activeElement) && /input|textarea|select/i.test(document.activeElement.tagName)) {
    if (p.partiel) majChat();
    return;
  }
  const html = geste(p.rendre(S));
  if (force || html !== dernierRendu) {
    const gardes = {};
    el.querySelectorAll('[data-garder]').forEach(i => { if (i.id) gardes[i.id] = i.value; });
    const scroll = el.scrollTop;
    // Mise a jour en direct : diff du DOM pour garder les boutons en place
    // (un clic pendant le rendu ne se perd plus).
    if (!force && !p.partiel) morph(el, html);
    else el.innerHTML = html;
    if (!force) {
      for (const [k, v] of Object.entries(gardes)) { const i = document.getElementById(k); if (i) i.value = v; }
      el.scrollTop = scroll;
    }
    dernierRendu = html;
  }
  if (p.partiel) majChat(force);
}

function majChat(force) {
  const l = $('#wf-chat-liste');
  if (!l) return;
  const bas = l.scrollHeight - l.scrollTop - l.clientHeight < 60;
  const html = listeChat(S);
  if (l.dataset.h !== String(html.length) || force) {
    l.innerHTML = html;
    l.dataset.h = String(html.length);
    if (bas || force) l.scrollTop = l.scrollHeight;
  }
}

// ══════════════════════════════════════════════════════════════════
// Carte : clics, survol, inspecteur
// ══════════════════════════════════════════════════════════════════
function armeesSur(i) { return S.armees.filter(a => a.case === i); }
function mesArmeesSur(i) { return armeesSur(i).filter(a => S.moi && a.proprio === S.moi.id); }

function clicCarte(i, e) {
  if (i < 0) return;
  if (S.ordre) { executerOrdre(i); return; }
  // HUD minimal : un clic sur la carte referme le panneau ouvert.
  if (S.panneau) { ouvrirPanneau('carte'); return; }
  // Un clic ailleurs referme le menu radial ouvert.
  if (radial) { fermerRadial(); return; }
  const miennes = mesArmeesSur(i);
  if (miennes.length && S.selCase === i) {
    // Clics successifs : on passe d'une armee a l'autre sur la meme case.
    const k = miennes.findIndex(a => a.id === S.selArmee);
    choisirArmee(k + 1 < miennes.length ? miennes[k + 1].id : null);
  } else if (miennes.length) {
    choisirArmee(miennes[0].id);
  } else if (!e?.shiftKey) {
    choisirArmee(null);
  }
  // Facon OpenFront : les actions de la case en cercle autour du curseur.
  choisirCase(null);
  ouvrirRadial(i, e);
}

// ── Menu radial (facon OpenFront) ─────────────────────────────────
// Clic gauche sur une case : ses actions en cercle autour du curseur.
// Une entree avec sous-menu remplace le cercle ; le bouton central revient
// en arriere ou ferme. Les entrees finales sont des boutons data-act :
// le meme gestionnaire que le reste de l'interface les execute.
let radial = null; // { i, pile: [entrees], x, y }

function ouvrirRadial(i, e) {
  const items = actionsRadiales(S, i);
  // Toujours le menu rond (jamais le panneau d'info auto) — demande utilisateur.
  if (items.length === 0) return;
  const r = $('#wf-carte').getBoundingClientRect();
  if (TACTILE) {
    radial = { i, pile: [items], x: 0, y: 0, ouvert: performance.now(), vx: e.clientX - r.left, vy: e.clientY - r.top };
    S.carte.selectionnerCase(i);
    dessinerRadial();
    return;
  }
  const x = Math.max(130, Math.min(r.width - 130, e.clientX - r.left));
  const y = Math.max(130, Math.min(r.height - 150, e.clientY - r.top));
  radial = { i, pile: [items], x, y };
  S.carte.selectionnerCase(i);
  dessinerRadial();
}

function fermerRadial() {
  if (!radial) return;
  radial = null;
  $('#wf-radial').hidden = true;
  if (S.selCase == null) S.carte.selectionnerCase(null);
}

/** Au doigt, chaque rond porte son nom : l'anneau s'etire (ovale) pour que
 *  les noms tiennent dans l'ecran. Renvoie la place de chaque rond. */
function anneauTactile(n) {
  const r = $('#wf-carte').getBoundingClientRect();
  const maxX = Math.max(60, Math.min(230, r.width / 2 - 42)), maxY = Math.max(60, r.height / 2 - 48);
  const tour = (a, b) => 2 * Math.PI * Math.sqrt((a * a + b * b) / 2);
  const voulu = n * 86;
  let a = Math.min(maxX, 116), b = Math.min(maxY, 122);
  while (tour(a, b) < voulu && (a < maxX || b < maxY)) { a = Math.min(maxX, a + 3); b = Math.min(maxY, b + 3); }
  // Ecart egal le long de l'ovale.
  const pas = 360, cumul = [0], pt = k => { const t = -Math.PI / 2 + 2 * Math.PI * k / pas; return [Math.cos(t) * a, Math.sin(t) * b]; };
  for (let k = 1; k <= pas; k++) { const [x, y] = pt(k), [u, v] = pt(k - 1); cumul.push(cumul[k - 1] + Math.hypot(x - u, y - v)); }
  const places = Array.from({ length: n }, (_, k) => pt(cumul.findIndex(c => c >= cumul[pas] * k / n)));
  // Ecran couche : trop bas pour lire au centre, le prix passe a cote.
  const cote = b < 105 && r.width > 2 * a + 270;
  radial.x = Math.max(a + 44, Math.min(r.width - a - (cote ? 224 : 44), radial.vx));
  radial.y = Math.max(b + 32, Math.min(r.height - b - 58, radial.vy));
  return { places, large: cote ? 170 : Math.max(92, 2 * a - 100), cote: cote ? a + 48 : 0 };
}

function dessinerRadial() {
  const el = $('#wf-radial');
  const items = radial.pile[radial.pile.length - 1];
  radial.arme = null;
  if (TACTILE) return dessinerRadialTactile(el, items);
  const n = items.length;
  const R = n <= 5 ? 92 : n <= 8 ? 114 : 138;
  const p = S.carte.proprio[radial.i] >= 0 ? S.pays.get(S.carte.proprio[radial.i]) : null;
  const titre = `${esc(nomCase(S, radial.i))}${p ? ` · ${esc(p.nom)}` : ''}`;
  el.style.left = radial.x + 'px';
  el.style.top = radial.y + 'px';
  el.innerHTML = items.map((it, k) => {
    const a = -Math.PI / 2 + (2 * Math.PI * k) / n;
    const pos = `--dx:${(Math.cos(a) * R).toFixed(1)}px;--dy:${(Math.sin(a) * R).toFixed(1)}px;--k:${k}`;
    const data = it.sous ? `data-rad="${k}"` : `data-act="${it.act}" ${Object.entries(it.data || {}).map(([c, v]) => `data-${c}="${esc(String(v))}"`).join(' ')}`;
    return `<button class="wf-rad-btn ${it.danger ? 'danger' : ''} ${it.off ? 'off' : ''} ${it.sous ? 'groupe' : ''}" style="${pos}" ${data}
      data-label="${esc(it.label)}" data-info="${esc(it.info || '')}" ${it.off ? 'disabled' : ''} aria-label="${esc(it.label)}">${ico(it.ico)}</button>`;
  }).join('') + `<button class="wf-rad-centre" data-rad="retour" aria-label="${radial.pile.length > 1 ? 'Retour' : 'Fermer'}">${ico(radial.pile.length > 1 ? 'arrow-left' : 'xmark')}</button>
    <div class="wf-rad-label" style="--r:${R}px"><b>${titre}</b><span></span></div>`;
  el.hidden = false;
  // Rejoue l'animation d'ouverture
  el.classList.remove('ouvert'); void el.offsetWidth; el.classList.add('ouvert');
}

function dessinerRadialTactile(el, items) {
  const { places, large, cote } = anneauTactile(items.length);
  const p = S.carte.proprio[radial.i] >= 0 ? S.pays.get(S.carte.proprio[radial.i]) : null;
  const sous = radial.pile.length > 1;
  el.style.left = radial.x + 'px';
  el.style.top = radial.y + 'px';
  el.innerHTML = items.map((it, k) => `<button class="wf-rad-btn ${it.danger ? 'danger' : ''} ${it.off ? 'off' : ''} ${it.sous ? 'groupe' : ''}"
      style="--dx:${places[k][0].toFixed(1)}px;--dy:${places[k][1].toFixed(1)}px;--k:${k}" data-tact="${k}">${ico(it.ico)}<span class="wf-rad-nom">${esc(it.label)}</span></button>`).join('')
    + `<div class="wf-rad-coeur ${cote ? 'cote' : ''}" style="max-width:${large}px;left:${cote}px"><b>${esc(nomCase(S, radial.i))}${p ? ` · ${esc(p.nom)}` : ''}</b><span></span>
      <button data-rad="retour">${ico(sous ? 'arrow-left' : 'xmark')} ${sous ? 'Retour' : 'Fermer'}</button></div>`;
  el.hidden = false;
  el.classList.remove('ouvert'); void el.offsetWidth; el.classList.add('ouvert');
}
/** Toucher un rond. Ce qui coute ou ne se rattrape pas demande un second
 *  appui, une fois le prix lu ; un rond grise dit pourquoi il l'est. */
function toucherRadial(b) {
  const k = +b.dataset.tact, it = radial.pile[radial.pile.length - 1][k];
  if (it.sous && !it.off) { radial.pile.push(it.sous); dessinerRadial(); return; }
  const lire = it.off || (radial.arme !== k && (it.danger || ['construire', 'ameliorer', 'produire', 'embargo'].includes(it.act)));
  if (lire) {
    radial.arme = it.off ? null : k;
    $('#wf-radial').querySelectorAll('.wf-rad-btn').forEach(x => x.classList.toggle('arme', x === b && !it.off));
    $('#wf-radial').querySelector('.wf-rad-coeur > span').innerHTML = `${esc(it.label)}${it.info ? `<small>${esc(it.info)}</small>` : ''}${it.off ? '' : '<em>Touchez encore pour valider</em>'}`;
    return;
  }
  // Un vrai bouton data-act, pour le gestionnaire commun.
  const f = document.createElement('button');
  f.dataset.act = it.act;
  for (const [c, v] of Object.entries(it.data || {})) f.setAttribute('data-' + c, v);
  f.hidden = true;
  $('#wf-carte').appendChild(f);
  f.click(); f.remove();
  fermerRadial();
}

// Safari ignore parfois touch-action : on refuse aussi son zoom de page.
document.addEventListener('gesturestart', e => e.preventDefault());

function initRadial() {
  const el = $('#wf-radial');
  const label = () => el.querySelector('.wf-rad-label');
  el.addEventListener('mouseover', e => {
    const b = e.target.closest('.wf-rad-btn');
    const l = label();
    if (!l) return;
    if (!b) { l.querySelector('span').textContent = ''; return; }
    l.querySelector('span').innerHTML = `${esc(b.dataset.label)}${b.dataset.info ? `<small>${esc(b.dataset.info)}</small>` : ''}`;
  });
  el.addEventListener('click', e => {
    const b = e.target.closest('button');
    if (!b || !radial) return;
    // Le navigateur envoie aussi un clic a l'endroit de l'appui qui vient
    // d'ouvrir le menu : sans cela, il toucherait aussitot « Fermer ».
    if (TACTILE && performance.now() - radial.ouvert < 350) { e.stopPropagation(); return; }
    if (b.dataset.tact != null) { e.stopPropagation(); toucherRadial(b); return; }
    if (b.dataset.rad === 'retour') {
      if (radial.pile.length > 1) { radial.pile.pop(); dessinerRadial(); } else fermerRadial();
      return;
    }
    if (b.dataset.rad != null) {
      const it = radial.pile[radial.pile.length - 1][+b.dataset.rad];
      radial.pile.push(it.sous);
      dessinerRadial();
      return;
    }
    // Action finale : executee par le gestionnaire global (data-act), puis on ferme.
    if (b.dataset.act) setTimeout(fermerRadial, 0);
  });
  // Molette ou glisser sur la carte : le menu ne suit pas la camera, on le ferme.
  $('#wf-carte').addEventListener('wheel', fermerRadial, { passive: true });
}


// Clic droit : avec une armee selectionnee, l'ordre habituel ; sinon on
// envoie une part des troupes sur la case (facon OpenFront).
function clicDroitCarte(i) {
  if (i < 0) return;
  fermerRadial();
  if (S.ordre) { annulerOrdre(); return; }
  const a = S.armees.find(x => x.id === S.selArmee);
  if (a && S.moi && a.proprio === S.moi.id) {
    if (a.dom === 'terre' || a.dom === 'mer') agir('deplacer', { armee: a.id, cible: i });
    else if (a.dom === 'air') demarrerOrdre('mission', a);
    return;
  }
  if (S.moi && !S.moi.elimine) envoyerTroupes(i);
}

function envoyerTroupes(i) {
  if (S.carte.proprio[i] === S.moi.id) { toast('Cette province est déjà à vous. Faites un clic droit sur une case voisine.', 'info'); return; }
  agir('etendre', { case: i, ratio: S.ratio });
}

/** Curseur de troupes en bas a gauche de la carte. */
/** Propositions recues (paix, pacte, alliance) : a accepter ou refuser. */
function majPropositions() {
  const el = $('#wf-propositions');
  if (!el) return;
  const m = S.moi;
  const recues = m ? S.propositions.filter(x => x.a === m.id) : [];
  const dec = m && !m.elimine ? m.choix?.decision : null;
  const attend = dec ? `<div class="wf-proposition">${ico(dec.icone)}<span><b>${esc(dec.titre)}</b> : une décision à prendre</span>
      <button class="wf-btn petit" data-act="decision_voir">Décider</button></div>` : '';
  const html = attend + recues.map(x => {
    const p = S.pays.get(x.de);
    const quoi = texteProposition(x);
    return `<div class="wf-proposition">${drapeau(p, 22)}<span><b>${esc(p?.nom || '?')}</b> ${quoi}</span>
      <button class="wf-btn petit" data-act="repondre" data-pays="${x.de}" data-genre="${x.genre}" data-accepte="1">Accepter</button>
      <button class="wf-btn-ic" data-act="repondre" data-pays="${x.de}" data-genre="${x.genre}" data-accepte="0" title="Refuser">${ico('xmark')}</button></div>`;
  }).join('');
  if (el.dataset.h !== html) { el.innerHTML = html; el.dataset.h = html; }
  el.hidden = !html;
}

function majTroupes() {
  const el = $('#wf-troupes');
  if (!el) return;
  const m = S.moi;
  el.hidden = !m || m.elimine;
  if (el.hidden) return;
  const max = Math.max(1, m.bilan.troupes_max);
  $('#wf-troupes-n').textContent = fmt(m.troupes);
  const form = $('#wf-troupes-form');
  if (form) form.textContent = m.bilan.recrues >= 1 ? `+ ${fmt(m.bilan.recrues)} en formation` : '';
  $('#wf-troupes-max').textContent = fmt(max);
  $('#wf-troupes-barre').style.width = (Math.min(1, m.troupes / max) * 100).toFixed(1) + '%';
  $('#wf-ratio-envoi').textContent = fmt(Math.floor(m.troupes * S.ratio));
  const r = $('#wf-ratio');
  if (document.activeElement !== r) r.value = Math.round(S.ratio * 100);
  r.style.setProperty('--pct', ((r.value - r.min) / (r.max - r.min) * 100).toFixed(1) + '%');
  $('#wf-ratio-val').textContent = Math.round(S.ratio * 100) + ' %';
  document.querySelectorAll('#wf-troupes [data-ratio]').forEach(b => b.classList.toggle('actif', Math.round(S.ratio * 100) === +b.dataset.ratio));
  const nb = S.attaques.filter(a => a.de === m.id && a.cible == null).length;
  const bat = batailles(S);
  $('#wf-troupes-off').innerHTML = (bat.length ? `<button class="wf-lien wf-troupes-bat" data-act="bataille_ouvrir" data-id="${bat[0].id}">${ico('explosion')} ${bat.length} bataille${bat.length > 1 ? 's' : ''}</button>` : '')
    + (nb ? `<span>${nb} expansion${nb > 1 ? 's' : ''}</span>` : '');
}

function choisirRatio(pct) {
  S.ratio = Math.min(1, Math.max(0.05, pct / 100));
  try { localStorage.setItem('wf-ratio', String(S.ratio)); } catch (x) {}
  majTroupes();
  if (S.selCase != null) majInspecteur(true);
}

function survolCarte(i, e) {
  const t = $('#wf-survol');
  // La case selectionnee a deja son menu juste a cote : pas d'infobulle.
  if (i == null || !S.defs || i === S.selCase) { t.hidden = true; return; }
  const p = S.carte.proprio[i] >= 0 ? S.pays.get(S.carte.proprio[i]) : null;
  const b = S.carte.bat[i];
  const d = S.carte.depot[i];
  const nb = armeesSur(i).length;
  let dist = '';
  if (S.ordre) {
    const a = S.armees.find(x => x.id === S.ordre.armee);
    if (a) dist = ` · ${S.g.distance(a.case, i)} cases`;
  }
  const reel = S.reel && S.reel.regions[i] ? S.reel.parK.get(S.reel.regions[i]) : null;
  const chef = reel ? dirigeant(reel.k) : null;
  t.innerHTML = `<b>${esc(nomCase(S, i))}</b>${dist}
    ${p ? `<div>${drapeau(p, 16)} ${esc(p.nom)}</div>` : ''}
    ${reel && (!p || p.pays_reel !== reel.k) ? `<div>${ico('map-location-dot')} ${esc(reel.nom)}${chef ? '' : ' · pays libre'}</div>` : ''}
    ${S.reel && !p && !reel && S.carte.terrain[i] >= 2 && S.carte.terrain[i] <= 7 ? `<div>${ico('map-location-dot')} Terre libre : clic droit pour l'annexer</div>` : ''}
    ${b ? `<div>${ico(S.defs.batiments.find(x => x.id === b)?.icone)} ${esc(S.defs.batiments.find(x => x.id === b)?.nom)} ${S.carte.niv[i]}</div>` : ''}
    ${d ? `<div>${ico(S.defs.depots[d].icone)} ${esc(S.defs.depots[d].nom)}</div>` : ''}
    ${ligneHabitants(i)}
    ${S.carte.enRevolte.has(i) ? `<div class="neg">${ico('fire')} En révolte</div>` : ''}
    ${S.carte.irr[i] ? `<div class="neg">${ico('radiation')} Zone irradiée</div>` : ''}
    ${nb ? `<div>${ico('flag')} ${nb} armée${nb > 1 ? 's' : ''}</div>` : ''}`;
  t.hidden = false;
  const r = $('#wf-carte').getBoundingClientRect();
  t.style.left = Math.min(r.width - 230, e.clientX - r.left + 16) + 'px';
  t.style.top = Math.min(r.height - 120, e.clientY - r.top + 14) + 'px';
}

/** Habitants (approximatifs) et religion d'une case de terre. */
function ligneHabitants(i, cls = '') {
  if (!S.defs.terrains[S.carte.terrain[i]].terre) return '';
  const h = S.carte.habitants(i);
  const r = S.carte.relDefs.get(S.carte.rel[i]);
  const n = h >= 1000 ? `${(h / 1000).toFixed(h >= 10000 ? 0 : 1).replace('.', ',')} k` : `${Math.round(h / 10) * 10}`;
  return `<div class="${cls}">${ico('people-group')} ${n} habitants${r ? ` · <span class="wf-rel-pastille" style="--rc:${r.couleur}"></span>${esc(r.nom)}` : ''}</div>`;
}

function choisirCase(i) {
  S.selCase = i;
  S.carte.selectionnerCase(i);
  if (i != null) $('#wf-survol').hidden = true;
  majInspecteur();
  if (S.panneau === 'construction') majPanneau(true);
}

function choisirArmee(id) {
  S.selArmee = id;
  S.carte.selectionnerArmee(id);
  majInspecteur();
  if (S.panneau === 'armee') majPanneau(true);
}

let dernierInsp = '';
function majInspecteur(force) {
  const el = $('#wf-inspecteur');
  const i = S.selCase;
  if (i == null || !S.defs) { el.hidden = true; return; }
  const m = S.moi;
  const t = S.defs.terrains[S.carte.terrain[i]];
  const pid = S.carte.proprio[i];
  const p = pid >= 0 ? S.pays.get(pid) : null;
  const b = S.carte.bat[i];
  const bd = b ? S.defs.batiments.find(x => x.id === b) : null;
  const d = S.carte.depot[i];
  const rel = p && m && p.id !== m.id ? (S.relations[p.id]?.etat || 'paix') : null;
  const vue = !S.carte.vision || S.carte.vision[i];

  let actions = menuCase(S, i);
  // Troupes (facon OpenFront) : terre neutre ou ennemie qui touche votre
  // territoire, ou cote lointaine (debarquement depuis un chantier naval).
  if (m && !m.elimine && p && p.id !== m.id && !p.elimine) actions += menuDiplomatie(S, p);
  if (m && !m.elimine && t.terre && pid !== m.id) {
    const touche = S.g.voisins(i).some(v => v >= 0 && S.carte.proprio[v] === m.id);
    const ennemi = pid >= 0 && rel === 'guerre';
    const port = S.cotes?.[i] === '1' && S.carte.proprio.some((o, k) => o === m.id && (
      (S.carte.bat[k] === 'port' && S.g.distance(k, i) <= S.defs.troupes.portee_bateau)
      || (S.cotes[k] === '1' && S.g.distance(k, i) <= S.defs.troupes.portee_cote)));
    if ((pid < 0 || ennemi) && (touche || port)) actions += menuTroupes(S, i, !touche ? 'bateau' : pid < 0 ? 'neutre' : 'attaque');
  }

  const liste = armeesSur(i);
  const armeesHtml = liste.map(a => {
    const ap = S.pays.get(a.proprio);
    const mienne = m && a.proprio === m.id;
    const u = S.defs.unites.find(x => x.id === a.principal);
    return `<div class="wf-insp-armee ${a.id === S.selArmee ? 'actif' : ''} ${mienne ? 'cliquable' : ''}" ${mienne ? `data-act="sel_armee" data-armee="${a.id}"` : ''}>
      <span class="wf-pastille-armee" style="background:${esc(ap?.couleur || '#607d8b')};color:${contraste(ap?.couleur || '#607d8b')}">${ico(u?.icone)}</span>
      <div class="wf-ligne-corps"><b>${mienne ? esc(a.nom) : esc(ap?.nom || '?')}</b>
      <small>${a.unites ? Object.entries(a.unites).map(([k, n]) => `${n} ${esc(S.defs.unites.find(x => x.id === k)?.nom || k)}`).join(', ') : `environ ${a.estimation} unités`}</small></div>
    </div>`;
  }).join('');

  const html = `<div class="wf-insp-tete" style="--pc:${esc(p?.couleur || t.couleur)}">
      <span class="wf-carre" style="background:${t.couleur}"></span>
      <div class="wf-ligne-corps"><b>${esc(t.nom)}</b> <small>(${S.g.xy(i).join(', ')})${S.cotes[i] === '1' ? ' · côte' : ''}</small></div>
      <button class="wf-btn-ic" data-act="reduire_insp" title="${S.inspReduit ? 'Agrandir' : 'Réduire'}">${ico(S.inspReduit ? 'chevron-up' : 'chevron-down')}</button>
      <button class="wf-btn-ic" data-act="deselection" title="Fermer (Échap)">${ico('xmark')}</button>
    </div>
    <div class="wf-insp-corps" ${S.inspReduit ? 'hidden' : ''}>
      <div class="wf-insp-ligne">${p ? `${drapeau(p, 20)} <b>${esc(p.nom)}</b> ${m && p.id === m.id ? '<span class="wf-puce accent">vous</span>' : rel ? `<span class="wf-rel ${rel}">${rel === 'guerre' ? 'En guerre' : rel === 'pna' ? 'Pacte' : 'Paix'}</span>` : ''}` : `${ico('flag')} <i>Territoire neutre</i>`}</div>
      ${d ? `<div class="wf-insp-ligne">${ico(S.defs.depots[d].icone, '', `color:${S.defs.depots[d].couleur}`)} ${esc(S.defs.depots[d].nom)}</div>` : ''}
      ${bd ? `<div class="wf-insp-ligne">${ico(bd.icone)} ${esc(bd.nom)} <b>niv. ${S.carte.niv[i]}</b></div>` : ''}
      ${ligneHabitants(i, 'wf-insp-ligne')}
      ${S.carte.enRevolte.has(i) ? `<div class="wf-insp-ligne neg">${ico('fire')} Province en révolte : <button class="wf-lien" data-act="ouvrir" data-panneau="population">rétablir l'ordre</button></div>` : ''}
      ${S.carte.irr[i] ? `<div class="wf-insp-ligne neg">${ico('radiation')} Zone irradiée</div>` : ''}
      ${t.terre ? `<div class="wf-insp-ligne petit">${ico('person-hiking')} Déplacement ×${String(t.cout_mvt).replace('.', ',')} · ${ico('shield-halved')} défense +${Math.round(t.defense * 100)} %</div>` : ''}
      ${!vue ? `<div class="wf-insp-ligne petit">${ico('eye-slash')} Hors de votre champ de vision</div>` : ''}
      ${armeesHtml ? `<div class="wf-insp-armees">${armeesHtml}</div>` : ''}
      ${actions}
      ${carteArmee()}
    </div>`;
  // Re-rendu a chaque tick : on garde le defilement et les quantites
  // saisies, et on ne touche a rien pendant une saisie.
  const saisie = el.contains(document.activeElement) && /input|select|textarea/i.test(document.activeElement.tagName);
  if (force || (!saisie && (html !== dernierInsp || el.hidden))) {
    const gardes = {};
    el.querySelectorAll('[data-garder]').forEach(x => { if (x.id) gardes[x.id] = x.value; });
    const scroll = el.scrollTop;
    const memeCase = el.dataset.case === String(i);
    el.innerHTML = html;
    el.dataset.case = i;
    if (memeCase) {
      for (const [k, v] of Object.entries(gardes)) { const x = document.getElementById(k); if (x && el.contains(x)) x.value = v; }
      el.scrollTop = scroll;
    }
    dernierInsp = html;
  }
  el.hidden = false;
}

// ── Suivi de la carte : menu ancre a la case, comptes a rebours ──
// Le menu de la case selectionnee s'ouvre juste a cote d'elle et la
// suit quand on deplace la camera (sauf sur petit ecran, ou il reste
// en bas). Au-dessus de chaque chantier / production en cours, une
// etiquette affiche le temps restant, interpole entre deux ticks.
const PETIT_ECRAN = matchMedia('(max-width: 760px), (max-height: 480px)');
let recuA = performance.now();
const etiquettes = new Map(); // cle -> element

function placerInspecteur() {
  const el = $('#wf-inspecteur');
  if (el.hidden || S.selCase == null) return;
  if (PETIT_ECRAN.matches) { el.classList.remove('ancre'); el.style.left = el.style.top = ''; return; }
  const zone = $('#wf-carte');
  const W = zone.clientWidth, H = zone.clientHeight;
  const w = el.offsetWidth, h = el.offsetHeight;
  const p = S.carte.ecranDe(S.selCase, 0.3);
  const marge = 10, ecart = 26;
  let x = p.x + ecart;
  if (x + w > W - marge) x = p.x - ecart - w;          // pas la place a droite : a gauche
  x = Math.max(marge, Math.min(W - w - marge, x));
  let y = p.y - Math.min(70, h / 2);
  y = Math.max(58, Math.min(H - h - marge, y));        // sous la barre d'outils
  el.classList.add('ancre');
  el.style.left = Math.round(x) + 'px';
  el.style.top = Math.round(y) + 'px';
}

function tachesEnCours() {
  const m = S.moi;
  if (!m || m.elimine) return [];
  const ecoule = (performance.now() - recuA) / 1000 * S.vitesse;
  const out = [];
  const vit = Math.max(0.01, m.bilan.vitesse);
  m.chantiers.forEach(c => {
    const actif = true; // plus de file d'attente : tous les chantiers avancent
    const v = vit;
    const d = S.defs.batiments.find(x => x.id === c.bat);
    const reste = actif ? Math.max(0, c.reste / v - ecoule) / S.vitesse : null;
    out.push({ cle: 'c' + c.id, case: c.case, icone: d?.icone || 'helmet-safety', reste, prog: 1 - (actif ? reste * S.vitesse * v : c.reste) / c.total });
  });
  const robot = 1 + 0.07 * (m.mods.robotique || 0);
  const vues = new Set();
  for (const p of m.productions) {
    if (vues.has(p.case)) continue; // seule la tete de file avance
    vues.add(p.case);
    const niv = Math.max(1, S.carte.niv[p.case] || 1);
    const taux = (1 + 0.25 * (niv - 1)) * (1 + (vit - 1) * 0.5) * robot;
    const reste = Math.max(0, p.reste / taux - ecoule) / S.vitesse;
    const u = S.defs.unites.find(x => x.id === p.unite);
    const file = m.productions.filter(x => x.case === p.case).length;
    out.push({ cle: 'p' + p.id, case: p.case, icone: u?.icone || 'industry', reste, qte: p.qte, file, prog: 1 - reste * S.vitesse * taux / p.total, prod: true });
  }
  return out;
}

function placerEtiquettes() {
  const zone = $('#wf-carte');
  const loin = S.carte.cam.d > 75;
  const taches = loin ? [] : tachesEnCours();
  // Plusieurs taches sur une meme case : on les empile.
  const parCase = new Map();
  const vues = new Set();
  for (const t of taches) {
    const rang = parCase.get(t.case) || 0;
    parCase.set(t.case, rang + 1);
    const p = S.carte.ecranDe(t.case, 1.9);
    if (!p.devant || p.x < -60 || p.y < -30 || p.x > zone.clientWidth + 60 || p.y > zone.clientHeight + 30) continue;
    let el = etiquettes.get(t.cle);
    if (!el) {
      el = document.createElement('div');
      el.className = 'wf-minuteur' + (t.prod ? ' prod' : '');
      zone.appendChild(el);
      etiquettes.set(t.cle, el);
    }
    vues.add(t.cle);
    const texte = t.reste == null ? 'en attente' : t.reste < 1 ? 'terminé' : minuteur(t.reste);
    const html = `${ico(t.icone)}${t.qte > 1 ? `<small>${t.qte}×</small>` : ''}<b>${texte}</b>${t.file > 1 ? `<small>+${t.file - 1}</small>` : ''}<span style="width:${Math.round(Math.max(0, Math.min(1, t.prog)) * 100)}%"></span>`;
    if (el._html !== html) { el.innerHTML = html; el._html = html; }
    el.classList.toggle('attente', t.reste == null);
    el.style.transform = `translate(${Math.round(p.x)}px, ${Math.round(p.y - rang * 24)}px) translate(-50%, -100%)`;
  }
  for (const [k, el] of etiquettes) if (!vues.has(k)) { el.remove(); etiquettes.delete(k); }
}

function minuteur(s) {
  s = Math.ceil(s);
  const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, r = s % 60;
  return h ? `${h}:${String(m).padStart(2, '0')}:${String(r).padStart(2, '0')}` : `${m}:${String(r).padStart(2, '0')}`;
}

function suivreCarte() {
  requestAnimationFrame(suivreCarte);
  if (document.hidden || !S.pret || !S.carte) return;
  placerInspecteur();
  placerEtiquettes();
}
requestAnimationFrame(suivreCarte);

function carteArmee() {
  const a = S.armees.find(x => x.id === S.selArmee);
  if (!a || !S.moi || a.proprio !== S.moi.id) return '';
  const st = statutArmee(S, a);
  const unites = Object.keys(a.unites || {}).map(k => S.defs.unites.find(u => u.id === k)).filter(Boolean);
  const portee = Math.max(0, ...unites.filter(u => u.domaine === 'terre' || u.domaine === 'mer').map(u => u.portee));
  const autres = mesArmeesSur(a.case).filter(x => x.id !== a.id && x.dom === a.dom);
  let boutons = '';
  if (a.dom === 'terre' || a.dom === 'mer') {
    boutons += `<button class="wf-btn petit" data-act="ordre" data-type="deplacer">${ico('route')} Déplacer</button>`;
    if (portee > 0) boutons += `<button class="wf-btn petit secondaire" data-act="ordre" data-type="bombarder">${ico('bomb')} Bombarder</button>`;
    if (a.chemin?.length || a.assaut != null || a.bombarde != null) boutons += `<button class="wf-btn petit secondaire" data-act="arreter">${ico('hand')} Halte</button>`;
  } else if (a.dom === 'air') {
    boutons += `<button class="wf-btn petit" data-act="ordre" data-type="mission">${ico('jet-fighter')} Mission de frappe</button>`;
  } else if (a.dom === 'missile') {
    for (const u of unites) boutons += `<button class="wf-btn petit ${u.id === 'missile_nucleaire' ? 'danger' : ''}" data-act="ordre" data-type="missile" data-genre="${u.id}">${ico(u.icone)} Tirer : ${esc(u.nom)}</button>`;
  }
  if (a.total > 1 && (a.dom === 'terre' || a.dom === 'mer')) boutons += `<button class="wf-btn petit secondaire" data-act="scinder_form">${ico('code-branch')} Scinder</button>`;
  for (const o of autres) boutons += `<button class="wf-btn petit secondaire" data-act="fusionner" data-avec="${o.id}">${ico('object-group')} Fusionner avec ${esc(o.nom)}</button>`;
  boutons += `<button class="wf-btn-ic" data-act="renommer_form" title="Renommer">${ico('pen')}</button>`;
  boutons += `<button class="wf-btn-ic danger" data-act="dissoudre" title="Démobiliser">${ico('trash')}</button>`;
  return `<div class="wf-insp-selection">
    <div class="wf-insp-sel-tete">${ico('crosshairs')}<b>${esc(a.nom)}</b><span class="wf-puce ${st.c}">${ico(st.i)}${esc(st.t)}</span></div>
    <div class="wf-compos">${unites.map(u => `<span class="wf-compo" title="${esc(u.nom)}">${ico(u.icone)}${a.unites[u.id]}</span>`).join('')}
      <small>${ico('gauge-high')} ${String(a.vitesse).replace('.', ',')} cases/min${a.blessures ? ` · ${ico('heart-crack')} ${fmt(a.blessures)} PV de dégâts` : ''}</small></div>
    <div class="wf-boutons">${boutons}</div>
  </div>`;
}

function majAlertes() {
  const el = $('#wf-missiles');
  if (!S.moi) { el.hidden = true; return; }
  const entrants = S.missiles.filter(x => x.proprio !== S.moi.id && S.carte.proprio[x.cible] === S.moi.id);
  if (!entrants.length) { el.hidden = true; return; }
  el.hidden = false;
  el.innerHTML = entrants.map(x => {
    const u = S.defs.unites.find(k => k.id === x.genre);
    const reste = (1 - x.progres) * x.duree / S.vitesse;
    return `<button class="wf-alerte-missile ${x.genre === 'missile_nucleaire' ? 'nucl' : ''}" data-act="voir" data-case="${x.cible}">
      ${ico(u?.icone || 'rocket')}<b>${esc(u?.nom || 'Missile')}</b> de ${esc(S.pays.get(x.proprio)?.nom || '?')} · impact ${duree(reste)}</button>`;
  }).join('');
}

// ══════════════════════════════════════════════════════════════════
// Ordres cibles (deplacement, bombardement, mission, missile)
// ══════════════════════════════════════════════════════════════════
function demarrerOrdre(type, a, genre) {
  const unites = Object.keys(a.unites || {}).map(k => S.defs.unites.find(u => u.id === k)).filter(Boolean);
  let portee = null, couleur = '#ffffff', texte = '';
  if (type === 'deplacer') texte = `Choisissez la destination de ${a.nom}.`;
  if (type === 'bombarder') { portee = Math.max(...unites.filter(u => u.portee > 0 && u.domaine !== 'air').map(u => u.portee)); couleur = '#ffb300'; texte = 'Choisissez la case à bombarder.'; }
  if (type === 'mission') { portee = Math.min(...unites.map(u => u.portee)); couleur = '#40c4ff'; texte = `Choisissez la cible du raid (rayon d'action ${portee} cases).`; }
  if (type === 'missile') {
    const u = S.defs.unites.find(x => x.id === genre);
    portee = u.portee > 900 ? null : u.portee;
    couleur = genre === 'missile_nucleaire' ? '#ff1744' : '#ff9100';
    texte = `Choisissez la cible du ${u.nom.toLowerCase()}${portee ? ` (portée ${portee} cases)` : ''}.`;
  }
  S.ordre = { type, armee: a.id, genre, portee };
  S.carte.visee = true;
  if (portee) S.carte.setZone(S.g.rayon(a.case, portee), couleur); else S.carte.setZone(null);
  const c = $('#wf-consigne');
  c.innerHTML = `${ico('crosshairs')} ${esc(texte)} <button class="wf-lien" data-act="annuler_ordre">${TACTILE ? 'Annuler' : 'Annuler (Échap)'}</button>`;
  c.hidden = false;
}

function annulerOrdre() {
  S.ordre = null;
  S.carte.visee = false;
  S.carte.survolMesh.visible = false;
  S.carte.setZone(null);
  $('#wf-consigne').hidden = true;
}

function demarrerOrdreSpecial(objet) {
  S.ordre = { type: 'special', objet };
  S.carte.visee = true;
  S.carte.setZone(null);
  const c = $('#wf-consigne');
  c.innerHTML = `${ico('crosshairs')} Choisissez la cible de la ${esc(nomObjet(S, objet).toLowerCase())} (portée illimitée, depuis votre silo). <button class="wf-lien" data-act="annuler_ordre">${TACTILE ? 'Annuler' : 'Annuler (Échap)'}</button>`;
  c.hidden = false;
}

/** Fenetre de lancement nucleaire : charge (matiere brute ou ogives fabriquees). */
const PUISSANCE_NUCL = { uranium: 1, plutonium: 1.5, ogive: 90, ogive_h: 2000 };
function lancerNucleaire(a, genre, i) {
  const m = S.moi;
  const cible = S.pays.get(S.carte.proprio[i]);
  const st = m.stock || {};
  const dispo = { uranium: m.ur_enrichi || 0, plutonium: st.Pu || 0, ogive: st.ogive_nucleaire || 0, ogive_h: st.ogive_h || 0 };
  const defaut = dispo.ogive_h >= 1 ? 'ogive_h' : dispo.ogive >= 1 ? 'ogive' : dispo.plutonium > dispo.uranium ? 'plutonium' : 'uranium';
  modaleOk = () => agir('missile', { armee: a.id, genre, ogive: 'nucleaire', cible: i, matiere: +val('n-kg') || 0, fissile: val('n-fissile'), explosifs: +val('n-expl') || 0 });
  modale(`<div class="wf-modale-tete">${ico('radiation')}<h2>Lancer une frappe nucléaire ?</h2></div>
    <p>Cible : <b>${esc(cible?.nom || 'cette zone')}</b>. Toute la planète verra le lancement. Le cœur de l'explosion devient une terre neutre et irradiée ; autour, les bâtiments sont détruits et les pertes dépendent de la densité de population. Plus la charge est grosse, plus le rayon est grand, <b>sans limite</b> : une charge énorme rase toute la carte, votre pays compris.</p>
    <div class="wf-form">
      <label>Charge
        <select id="n-fissile">
          <option value="uranium" ${defaut === 'uranium' ? 'selected' : ''}>Uranium enrichi : ${fmt(Math.floor(dispo.uranium))} kg</option>
          <option value="plutonium" ${defaut === 'plutonium' ? 'selected' : ''}>Plutonium (×1,5) : ${fmt(Math.floor(dispo.plutonium))} kg</option>
          <option value="ogive" ${defaut === 'ogive' ? 'selected' : ''}>Ogives nucléaires : ${fmt(Math.floor(dispo.ogive))} en stock</option>
          <option value="ogive_h" ${defaut === 'ogive_h' ? 'selected' : ''}>Bombes H : ${fmt(Math.floor(dispo.ogive_h))} en stock</option>
        </select></label>
      <label><span id="n-unite">Quantité</span><input type="number" id="n-kg" min="1" step="1" value="1"></label>
      <label id="n-expl-ligne">Explosifs de mise à feu <small>(matière brute seulement : minimum 5 + kg/4, jusqu'au double pour +30 % · ${fmt(st.explosifs || 0)} en stock)</small><input type="number" id="n-expl" min="0" value="0" placeholder="minimum"></label>
      <div class="wf-insp-ligne" id="n-rayon"></div>
      <div class="wf-insp-ligne neg" id="n-manque" hidden></div>
    </div>
    <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Annuler</button><button class="wf-btn danger" data-act="modale_ok">${ico('radiation')} Lancer</button></div>`);
  // Quantite proposee selon la charge choisie : 1 ogive, ou 20 kg de matiere
  // brute (au moins 5 kg, jamais plus que le stock), comme le verifie le serveur.
  const quantiteParDefaut = () => {
    const f = val('n-fissile');
    const champ = $('#n-kg');
    if (f.startsWith('ogive')) { champ.min = 1; champ.value = 1; }
    else { champ.min = 5; champ.value = Math.max(5, Math.min(20, Math.floor(dispo[f]))); }
  };
  // Rayon estime en direct (meme formule que le serveur).
  const maj = () => {
    const f = val('n-fissile');
    const q = Math.max(0, +val('n-kg') || 0);
    const ogive = f.startsWith('ogive');
    $('#n-unite').textContent = ogive ? 'Nombre' : 'Quantité (kg, au moins 5)';
    $('#n-expl-ligne').hidden = ogive;
    const manque = !ogive && q < 5 ? 'Il faut au moins 5 kg de matière fissile.'
      : q > Math.floor(dispo[f]) + 1e-9 ? `Stock insuffisant : vous en avez ${fmt(Math.floor(dispo[f]))}${ogive ? '' : ' kg'}.`
      : '';
    $('#n-manque').textContent = manque;
    $('#n-manque').hidden = !manque;
    const lancer = document.querySelector('#wf-modale [data-act="modale_ok"]');
    if (lancer) lancer.disabled = !!manque;
    // jeu.rs rayon_nucleaire : 5 kg de plutonium = 20 cases.
    const rayon = Math.min(Math.max(S.g.l, S.g.h), Math.floor(1 + 19 / Math.sqrt(7.5) * Math.sqrt(q * PUISSANCE_NUCL[f])));
    $('#n-rayon').innerHTML = `${ico('bullseye')} Rayon estimé : <b>${rayon} cases</b>${rayon >= Math.max(S.g.l, S.g.h) ? ' — <b class="neg">toute la carte</b>' : ''}`;
  };
  $('#n-fissile').addEventListener('change', () => { quantiteParDefaut(); maj(); });
  $('#n-kg').addEventListener('input', maj);
  quantiteParDefaut();
  maj();
}

async function executerOrdre(i) {
  const o = S.ordre;
  if (o.type === 'special') {
    annulerOrdre();
    const cible = S.pays.get(S.carte.proprio[i]);
    confirmer(`${ico('circle')} Lancer la ${esc(nomObjet(S, o.objet).toLowerCase())} ?`,
      `Vous allez frapper <b>${esc(cible?.nom || 'cette zone')}</b>. Rien ne peut l'intercepter. Cette décision est irréversible.`,
      'Lancer', () => agir('arme_speciale', { objet: o.objet, cible: i }), true);
    return;
  }
  const a = S.armees.find(x => x.id === o.armee);
  if (!a) { annulerOrdre(); return; }
  if (o.portee && S.g.distance(a.case, i) > o.portee) { toast('Cible hors de portée.', 'err'); return; }
  if (o.type === 'deplacer') { annulerOrdre(); agir('deplacer', { armee: a.id, cible: i }); return; }
  if (o.type === 'bombarder') { annulerOrdre(); agir('bombarder', { armee: a.id, cible: i }); return; }
  if (o.type === 'mission') { annulerOrdre(); agir('mission', { armee: a.id, cible: i }); return; }
  if (o.type === 'missile') {
    const nucl = o.genre === 'missile_nucleaire';
    annulerOrdre();
    if (nucl) lancerNucleaire(a, o.genre, i);
    else agir('missile', { armee: a.id, genre: o.genre, cible: i });
  }
}

// ══════════════════════════════════════════════════════════════════
// Notifications et fenetres
// ══════════════════════════════════════════════════════════════════
// ── Fenetre de bataille, en direct ──
S.bataille = null;
S.bataillesMat = {};
const batVues = new Set();
/** Une nouvelle offensive ennemie contre moi : la fenetre s'ouvre seule. */
function surveillerBatailles() {
  if (!S.moi) return;
  for (const a of batailles(S)) {
    if (batVues.has(a.id)) continue;
    batVues.add(a.id);
    if (a.cible === S.moi.id && S.bataille == null) S.bataille = a.id;
  }
}
let dernierBat = '';
function majBataille(force) {
  const el = $('#wf-bataille');
  if (!el) return;
  if (S.bataille != null && !batailles(S).some(a => a.id === S.bataille)) S.bataille = null;
  const html = S.bataille != null ? fenetreBataille(S) : '';
  el.hidden = !html;
  if (!html) { el.innerHTML = ''; dernierBat = ''; return; }
  if (!force && html === dernierBat) return;
  // Mise a jour sur place : les boutons restent cliquables chaque seconde.
  if (force) el.innerHTML = html; else morph(el, html);
  dernierBat = html;
}

// ── Parametres (gardes dans ce navigateur) ──
S.params = (() => { try { return JSON.parse(localStorage.getItem('wf-params') || '{}') || {}; } catch (x) { return {}; } })();
function sauverParams() { try { localStorage.setItem('wf-params', JSON.stringify(S.params)); } catch (x) {} }

/** Notification du navigateur « on vous attaque » (onglet cache seulement,
 *  une toutes les 15 s au plus). */
let derniereNotif = 0;
function notifierAttaque(ev, essai = false) {
  if (!S.params.notifAttaque || typeof Notification === 'undefined' || Notification.permission !== 'granted') return;
  if (!essai && (!document.hidden || Date.now() - derniereNotif < 15000)) return;
  derniereNotif = Date.now();
  // Android : seulement par le service worker (utilise si l'alerte jeu ferme est active).
  if (TACTILE && navigator.serviceWorker) {
    navigator.serviceWorker.getRegistration().then(r => r?.showNotification(`WFront${S.moi ? ' · ' + S.moi.nom : ''} : on vous attaque !`, { body: ev.texte, icon: 'static/img/alerte-192.png', badge: 'static/img/badge-96.png', tag: 'wf-attaque', renotify: true, data: { case: ev.case } })).catch(() => {});
    return;
  }
  try {
    const n = new Notification(`WFront${S.moi ? ' · ' + S.moi.nom : ''} : on vous attaque !`, { body: ev.texte, icon: 'static/img/wfront.svg', tag: 'wf-attaque', renotify: true });
    n.onclick = () => { window.focus(); if (ev.case != null) S.carte.centrerSur(ev.case, 30); n.close(); };
  } catch (x) {}
}

// ── Alertes jeu ferme (Web Push, service worker sw.js) ──
const versOctets = b => Uint8Array.from(atob(b.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
const poster = (url, corps) => fetch(url, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(corps || {}) });
async function activerPush() {
  const reg = await navigator.serviceWorker.register('sw.js');
  await navigator.serviceWorker.ready;
  const cle = versOctets((await (await fetch('api/push', { cache: 'no-store' })).json()).cle);
  let abo = await reg.pushManager.getSubscription();
  // Abonnement pris avec une ancienne cle du serveur : a refaire.
  const memeCle = abo?.options?.applicationServerKey && new Uint8Array(abo.options.applicationServerKey).join() === cle.join();
  if (abo && !memeCle) { await abo.unsubscribe(); abo = null; }
  abo ||= await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: cle });
  const j = abo.toJSON();
  const r = await poster('api/push', { endpoint: j.endpoint, p256dh: j.keys.p256dh, auth: j.keys.auth, langue: LANGUE });
  if (!r.ok) throw new Error((await r.json().catch(() => ({}))).erreur || '');
}
async function couperPush() {
  const reg = await navigator.serviceWorker.getRegistration();
  const abo = await reg?.pushManager.getSubscription();
  if (!abo) return;
  await poster('api/push/retirer', { endpoint: abo.endpoint }).catch(() => {});
  await abo.unsubscribe();
}
if ('serviceWorker' in navigator) {
  navigator.serviceWorker.addEventListener('message', e => { if (e.data?.voir != null && S.carte) S.carte.centrerSur(+e.data.voir, 30); });
  // Renouvelle l'abonnement a chaque visite (compte ou langue changes).
  if (S.params.push && typeof Notification !== 'undefined' && Notification.permission === 'granted') activerPush().catch(() => {});
}

// ── Sons (sons.js) : force selon la distance a la camera ──
reglerSons(S.params.sons);
function forceSon(i) {
  const [x, z] = S.carte.pos(i), c = S.carte.cam;
  return Math.max(0, 1 - Math.hypot(x - c.x, z - c.z) / (30 + c.d * 1.4)) * Math.min(1, 40 / Math.max(20, c.d));
}
function optionSon(k, v) { S.params.sons = { ...S.params.sons, [k]: v }; sauverParams(); reglerSons(S.params.sons); majBoutonSon(); }
function majBoutonSon() {
  const b = $('#wf-son'), on = S.params.sons?.tout !== false;
  if (b) { b.innerHTML = ico(on ? 'volume-high' : 'volume-xmark'); b.title = on ? 'Couper le son' : 'Remettre le son'; b.setAttribute('aria-label', b.title); }
}
majBoutonSon();
$('#wf-son')?.addEventListener('click', () => { optionSon('tout', S.params.sons?.tout === false); if (S.panneau === 'parametres') majPanneau(true); });

// ── Le Front : un numero par jour ──
function nouveauJournal(n, premier) {
  if (n === S.gazetteNum) return;
  const change = !premier && S.gazetteNum;
  S.gazetteNum = n;
  if (S.panneau === 'gazette') { S.params.gazetteLue = n; sauverParams(); chargerGazette(); }
  else if (change) { toast('Le Front du jour est paru.', 'info', 'newspaper'); son('journal'); }
}
async function chargerGazette() {
  try { S.gazette = await (await fetch('api/gazette', { cache: 'no-store' })).json(); } catch { S.gazette ||= { editions: [], prochaine: 0 }; }
  majPanneau(true);
}

// ── Invitation : code garde par la page d'accueil (/?ami=CODE) ──
async function chargerAmi() {
  let code = null;
  try { code = localStorage.getItem('wf-ami'); } catch {}
  if (!code) return;
  try {
    const r = await fetch('api/ami/' + encodeURIComponent(code), { cache: 'no-store' });
    if (r.ok) { S.ami = { code, ...await r.json() }; S.ami.nom = tr(S.ami.nom); }
    else if (r.status === 404) localStorage.removeItem('wf-ami');
  } catch {}
}
/** Distance (en cases) entre la capitale d'un vrai pays et celle de l'ami. */
function loinDeLAmi(p) {
  const l = S.g.l, a = S.ami.capitale, b = p.capitale;
  return b == null ? 1e9 : Math.hypot(a % l - b % l, Math.floor(a / l) - Math.floor(b / l));
}

// ── Mise a jour depuis GitHub (panneau d'administration) ──
async function majVerifier() {
  if (!S.maj) S.maj = { chargement: true };
  majPanneau(true);
  try { S.maj = await (await fetch('admin/maj?verifier=1', { credentials: 'same-origin' })).json(); }
  catch { S.maj = { autorise: true, git: true, fetch_ok: false, nouveautes: [], etat: {} }; }
  majPanneau(true);
}
async function majLancer() {
  const r = await fetch('admin/maj', { method: 'POST', credentials: 'same-origin' }).then(x => x.json()).catch(() => ({ erreur: 'Serveur injoignable.' }));
  if (!r.ok) { toast(tr(r.erreur) || 'Échec du lancement.', 'err'); return; }
  toast('Mise à jour lancée.', 'ok');
  // Suivi : le serveur redemarre pendant la mise a jour (requetes en echec = on reessaie).
  const suivre = async () => {
    try {
      const m = await (await fetch('admin/maj', { credentials: 'same-origin' })).json();
      S.maj = m; majPanneau(true);
      if (!m.en_cours && m.etat && (m.etat.etape === 'ok' || m.etat.etape === 'erreur')) { toast(tr(m.etat.message), m.etat.etape === 'ok' ? 'ok' : 'err'); return; }
    } catch {}
    setTimeout(suivre, 5000);
  };
  setTimeout(suivre, 2000);
}

function toast(texte, type = 'info', icone, caseCible) {
  if (!texte) return;
  const el = document.createElement('div');
  el.className = 'wf-toast ' + type;
  const ic = icone || { ok: 'circle-check', err: 'circle-xmark', alerte: 'triangle-exclamation', info: 'circle-info' }[type];
  el.innerHTML = `${ico(ic)}<span>${esc(geste(texte))}</span>`;
  if (caseCible != null) { el.classList.add('cliquable'); el.onclick = () => { S.carte.centrerSur(caseCible); choisirCase(caseCible); }; }
  const zone = $('#wf-toasts');
  zone.appendChild(el);
  while (zone.children.length > (PETIT_ECRAN.matches ? 2 : 5)) zone.firstChild.remove();
  setTimeout(() => { el.classList.add('sortie'); setTimeout(() => el.remove(), 400); }, type === 'alerte' ? 8000 : 4500);
}

let modaleOk = null;
function modale(html, { fermable = true, large = false } = {}) {
  const f = $('#wf-modale');
  f.innerHTML = `<div class="wf-modale ${large ? 'large' : ''}">${fermable ? `<button class="wf-modale-x" data-act="fermer_modale">${ico('xmark')}</button>` : ''}${html}</div>`;
  f.hidden = false;
  f.dataset.fermable = fermable ? '1' : '0';
  // Au doigt, le clavier couvrirait la moitie de la fenetre : on attend qu'on touche le champ.
  if (!TACTILE) setTimeout(() => f.querySelector('input:not([type=hidden]):not([type=color])')?.focus(), 50);
}
function fermerModale() { $('#wf-modale').hidden = true; $('#wf-modale').innerHTML = ''; modaleOk = null; }

function confirmer(titre, texte, bouton, ok, danger = false) {
  modaleOk = ok;
  modale(`<div class="wf-modale-tete"><h2>${titre}</h2></div><p>${texte}</p>
    <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Annuler</button>
    <button class="wf-btn ${danger ? 'danger' : ''}" data-act="modale_ok">${esc(bouton)}</button></div>`);
}

// ══════════════════════════════════════════════════════════════════
// Objectifs (le but du jeu, pas a pas)
// ══════════════════════════════════════════════════════════════════
const cleJoueur = k => `wf-${k}-${S.moi?.id}-${S.moi?.cree}`;
function memo(k, v) { try { if (v === undefined) return localStorage.getItem(cleJoueur(k)); localStorage.setItem(cleJoueur(k), v); } catch (x) { return null; } }

/** Rang de mon pays au classement general (1 = premier). */
function monRang() {
  const c = (S.classement || []).slice().sort((a, b) => (b.scores?.global || 0) - (a.scores?.global || 0));
  const k = c.findIndex(x => x.id === S.moi?.id);
  return { rang: k < 0 ? null : k + 1, total: c.length };
}

const OBJECTIFS = [
  { id: 'bat', ico: 'hammer', titre: 'Construisez un bâtiment',
    aide: 'Clic gauche sur une de vos cases, puis « Construire ». Une mine ou une carrière donne des minerais, un puits de pétrole des crédits.',
    fait: () => (S.moi.chantiers?.length > 0) || S.carte.bat.some((b, i) => b && b !== 'capitale' && S.carte.proprio[i] === S.moi.id) },
  { id: 'rech', ico: 'flask', titre: 'Lancez une recherche',
    aide: 'Menu « Mon pays » → Recherche : choisissez une technologie. Elle débloque bâtiments, unités et bonus.',
    fait: () => S.moi.recherche != null || (S.moi.techs?.length > 0) },
  { id: 'terre', ico: 'map-location-dot', titre: 'Agrandissez votre pays',
    aide: 'Clic droit sur une terre libre à côté de chez vous : vos troupes s\'en emparent, case par case.',
    fait: () => { const d = +memo('depart') || 0; return d > 0 && (S.moi.bilan?.cases || 0) >= d + 3; } },
  { id: 'unite', ico: 'person-military-rifle', titre: 'Recrutez des soldats',
    aide: 'Construisez une caserne, puis clic gauche dessus → « Produire » (infanterie, chars…).',
    fait: () => (S.moi.productions?.length > 0) || S.carte.bat.some((b, i) => b === 'caserne' && S.carte.proprio[i] === S.moi.id) && S.armees.filter(a => a.proprio === S.moi.id).length > 1 },
  { id: 'diplo', ico: 'handshake', titre: 'Trouvez un allié',
    aide: 'Cliquez sur un autre pays : proposez-lui un pacte de non-agression, ou rejoignez un bloc (menu « Alliances »).',
    fait: () => S.moi.bloc != null || Object.values(S.relations || {}).some(r => String(r.etat).toLowerCase() === 'pna') },
  { id: 'top', ico: 'trophy', titre: 'Entrez dans le top 10 mondial',
    aide: 'Le classement général compte l\'économie, l\'armée, le territoire, la technologie et la diplomatie.',
    fait: () => { const r = monRang(); return r.rang != null && r.total >= 2 && r.rang <= 10; } },
];

function majObjectifs() {
  const el = $('#wf-objectifs');
  if (!el) return;
  if (!S.moi || S.moi.elimine) { el.hidden = true; return; }
  // Taille de depart, pour l'objectif « agrandir ».
  if (!memo('depart') && S.moi.bilan?.cases) memo('depart', String(S.moi.bilan.cases));
  const faits = new Set((memo('objectifs') || '').split(',').filter(Boolean));
  let change = false;
  for (const o of OBJECTIFS) {
    if (!faits.has(o.id)) {
      try { if (o.fait()) { faits.add(o.id); change = true; toast(`Objectif atteint : ${o.titre}`, 'ok', 'circle-check'); } } catch (x) {}
    }
  }
  if (change) memo('objectifs', [...faits].join(','));
  const suivant = OBJECTIFS.find(o => !faits.has(o.id));
  const { rang, total } = monRang();
  const nom = S.moi.nom;
  el.hidden = false;
  el.classList.toggle('reduit', !!S.objReduit);
  el.innerHTML = `<div class="wf-obj-tete" data-act="objectifs_replier" title="Réduire / agrandir">
      ${ico('bullseye')}<div><b>But : faire de ${esc(nom)} la 1<sup>re</sup> puissance mondiale</b>
      <small>${rang ? `Vous êtes <b>${rang}<sup>e</sup></b> sur ${total} au classement` : 'Classement en cours de calcul…'} · ${faits.size}/${OBJECTIFS.length} objectifs</small></div>
      ${ico(S.objReduit ? 'chevron-down' : 'chevron-up', 'wf-obj-fleche')}</div>
    <div class="wf-obj-corps">
      ${suivant ? `<div class="wf-obj-actuel">${ico(suivant.ico)}<div><b>${esc(suivant.titre)}</b><p>${esc(geste(suivant.aide))}</p></div></div>` : `<div class="wf-obj-actuel">${ico('bullseye')}<div><b>Missions du jour</b><p>${esc(conseils(S)[0]?.titre || 'Le pays est bien tenu.')}${conseils(S)[0] ? ' : ' + esc(conseils(S)[0].texte) : ''}</p></div></div>`}
      <ol class="wf-obj-liste">${!suivant ? missionsCourtes(S) : OBJECTIFS.map(o => `<li class="${faits.has(o.id) ? 'fait' : o === suivant ? 'actuel' : ''}">${ico(faits.has(o.id) ? 'circle-check' : o.ico)}<span>${esc(o.titre)}</span></li>`).join('')}</ol>
      ${suivant ? `<button class="wf-lien" data-act="tuto">${ico('graduation-cap')} Revoir le tutoriel</button>` : `<button class="wf-lien" data-act="ouvrir" data-panneau="strategie">${ico('chess')} Ouvrir la stratégie</button>`}
    </div>`;
}
// ══════════════════════════════════════════════════════════════════
// Pendant votre absence : ce qui a change depuis la derniere visite
// ══════════════════════════════════════════════════════════════════
let absence = null, dernierPassage = 0;
function memoriserPassage() {
  const m = S.moi;
  if (!m || m.elimine) return;
  const t = Date.now();
  // Au premier etat : on garde l'ancien passage pour le rapport.
  if (!dernierPassage) { try { absence = JSON.parse(memo('passage') || 'null'); } catch (x) { absence = null; } }
  if (t - dernierPassage < 15000) return;
  dernierPassage = t;
  memo('passage', JSON.stringify({ t, cr: m.res[0], pop: m.pop, cases: m.bilan.cases, troupes: m.troupes, techs: m.techs.length, score: m.scores.global, op: m.opinion }));
}
function rapportAbsence() {
  const a = absence, m = S.moi;
  absence = null;
  if (!a || !m || Date.now() - a.t < 30 * 60000 || !$('#wf-modale').hidden) return;
  const ligne = (ic, nom, avant, apres, f = fmt) => { const d = Math.round(apres - avant); return `<div class="wf-stat">${ico(ic)}<b>${f(apres)}</b><span>${nom} <em class="${d >= 0 ? 'pos' : 'neg'}">${d >= 0 ? '+' : '−'}${f(Math.abs(d)).replace(' hab.', '')}</em></span></div>`; };
  const graves = S.evenements.filter(e => e.t > a.t && ['alerte', 'victoire', 'guerre', 'nucleaire', 'recherche', 'annonce', 'diplomatie'].includes(e.genre)).slice(-8).reverse();
  modale(`<div class="wf-modale-tete">${ico('newspaper')}<h2>Pendant votre absence</h2></div>
    <p>Vous étiez parti depuis ${duree(Math.floor((Date.now() - a.t) / 60000) * 60)}.</p>
    <div class="wf-stats deux">${ligne('coins', 'crédits', a.cr, m.res[0])}${ligne('people-group', 'habitants', a.pop, m.pop, fmtPop)}${ligne('map-location-dot', 'provinces', a.cases, m.bilan.cases)}${ligne('person-military-rifle', 'soldats', a.troupes, m.troupes)}${ligne('flask', 'technologies', a.techs, m.techs.length)}${ligne('ranking-star', 'score', a.score, m.scores.global)}</div>
    ${graves.length ? `<div class="wf-liste wf-absence">${graves.map(e => `<div class="wf-insp-ligne petit">${ico((ICONES_EVT[e.genre] || ['circle-info'])[0])} ${esc(e.texte)}</div>`).join('')}</div>` : '<p class="wf-note">Rien de grave ne s\'est passé.</p>'}
    <div class="wf-boutons fin">${m.choix?.decision ? `<button class="wf-btn secondaire" data-act="decision_voir">${ico('scale-balanced')} Prendre une décision</button>` : ''}<button class="wf-btn" data-act="fermer_modale">Reprendre les commandes</button></div>`);
}

// Sur telephone, les objectifs sont replies au depart : la carte d'abord.
S.objReduit = PETIT_ECRAN.matches;
try { const o = localStorage.getItem('wf-obj-reduit'); if (o != null) S.objReduit = !!o; } catch (x) {}

// ══════════════════════════════════════════════════════════════════
// Tutoriel : visite guidee de l'interface, etape par etape
// ══════════════════════════════════════════════════════════════════
const TUTO = [
  { cible: null, ico: 'earth-europe', titre: () => `Bienvenue, dirigeant de ${S.moi?.nom || 'votre pays'} !`,
    texte: () => `Vous dirigez un vrai pays, sur la vraie carte du monde. Les autres pays sont dirigés par d'<b>autres joueurs</b>, et le monde continue de tourner quand vous êtes absent.<br><br><b>Le but :</b> faire de votre pays la <b>première puissance mondiale</b> au classement, par l'économie, la science, la diplomatie… ou la guerre.` },
  { cible: '#wf-resbar', ico: 'coins', titre: () => 'Vos ressources',
    texte: () => `Crédits, minerais, électricité, population… Vos bâtiments les produisent chaque seconde. Le chiffre vert indique ce que vous gagnez par minute. Passez la souris dessus pour le détail.` },
  { cible: '#wf-carte-3d', ico: 'hand-pointer', titre: () => 'Construire',
    texte: () => `<b>Clic gauche</b> sur une de vos cases : un menu rond s'ouvre pour <b>construire</b> (mine, usine, caserne…), améliorer ou produire des troupes.<br><br>Pour vous déplacer : <b>glissez</b> la carte, <b>molette</b> pour zoomer, <b>clic droit + glisser</b> pour pivoter.`, centre: true },
  { cible: null, ico: 'industry', titre: () => 'Les bâtiments', large: true,
    texte: () => `Chaque bâtiment a un rôle. Faites défiler la liste : ceux marqués d'un cadenas se débloquent par la <b>recherche</b> (menu Mon pays).`,
    liste: listeBatimentsTuto },
  { cible: '#wf-troupes', ico: 'person-military-rifle', titre: () => 'Vos troupes',
    texte: () => `Votre réserve de troupes se remplit toute seule. <b>Clic droit</b> sur une case : une partie de vos troupes y part (réglez la part avec le curseur).<br>• Terre libre : vous l'annexez.<br>• Pays en guerre avec vous : vous l'envahissez.` },
  { cible: '[data-panneau="population"]', ico: 'people-group', titre: () => 'Votre population',
    texte: () => `Chaque case a des <b>habitants</b>, même avant d'être annexée : en la prenant, vous les récupérez.<br>• Vos bâtiments ont besoin d'<b>ouvriers</b>.<br>• Un <b>soldat est un habitant</b> : il passe par la caserne avant de servir.<br>• Une <b>prime de natalité</b> fait naître plus d'enfants.<br>• Les provinces d'une autre <b>religion</b> peuvent se révolter (mode de carte « Religions »).<br>1 jour réel = 2 ans dans le jeu.` },
  { cible: '#wf-menu', ico: 'bars', titre: () => 'Le menu',
    texte: () => `<b>Mon pays</b> : économie et recherche. <b>Usines</b> : fabriquer des produits. <b>Armées</b>, <b>Alliances</b> (blocs), <b>Marché</b> pour acheter et vendre, <b>Classement</b> et <b>Messages</b>.` },
  { cible: '.wf-menu-item[data-panneau="strategie"]', ico: 'chess', titre: () => 'Votre stratégie',
    texte: () => `Choisissez une <b>politique</b> et une <b>ambition</b>, accomplissez les <b>missions du jour</b>, et tranchez les <b>décisions</b> qui se présentent. Votre <b>conseiller</b> vous signale ce qui ne va pas.` },
  { cible: '#wf-objectifs', ico: 'bullseye', titre: () => 'Vos objectifs',
    texte: () => `Ici, l'objectif suivant vous dit quoi faire et comment. Suivez-les un par un : ils vous apprennent tout le jeu.` },
  { cible: '[data-panneau="aide"]', ico: 'book-open', titre: () => 'Besoin d\'aide ?',
    texte: () => `Le <b>Guide</b> explique chaque règle en détail. Vous pouvez revoir ce tutoriel à tout moment depuis le Guide ou vos objectifs. Bonne partie !` },
];
/** Liste des batiments constructibles, par categorie, pour le tutoriel. */
function listeBatimentsTuto() {
  if (!S.defs) return '';
  const techs = new Map((S.defs.techs || []).map(t => [t.id, t.nom]));
  const cats = new Map();
  for (const b of S.defs.batiments) {
    if (!b.constructible) continue;
    if (!cats.has(b.categorie)) cats.set(b.categorie, []);
    cats.get(b.categorie).push(b);
  }
  return `<div class="wf-tuto-liste">${[...cats].map(([c, l]) => `<h4>${esc(tr(c))}</h4>${l.map(b => `
    <div class="wf-tuto-bat"><span class="wf-tuto-bat-ic">${ico(b.icone)}</span><div><b>${esc(b.nom)}</b>${b.tech ? `<em>${ico('lock')} ${esc(techs.get(b.tech) || b.tech)}</em>` : ''}
    <small>${esc(b.desc)}</small></div></div>`).join('')}`).join('')}</div>`;
}
let tutoEtape = -1;
const tutoFait = () => { try { return !!localStorage.getItem('wf-tuto-fait'); } catch (x) { return true; } };

function lancerTuto(force = false) {
  if (!force && tutoFait()) return;
  if (!$('#wf-modale').hidden) return; // une fenetre est deja ouverte
  S.menuReduit = false; appliquerHud(); memoriserHud();
  tutoEtape = 0;
  afficherTuto();
}
function etapeTuto(d) {
  tutoEtape = Math.max(0, Math.min(TUTO.length - 1, tutoEtape + d));
  afficherTuto();
}
function finTuto() {
  tutoEtape = -1;
  $('#wf-tuto').hidden = true;
  try { localStorage.setItem('wf-tuto-fait', '1'); } catch (x) {}
}
function afficherTuto() {
  const z = $('#wf-tuto');
  const e = TUTO[tutoEtape];
  if (!e) return finTuto();
  const cible = e.cible ? document.querySelector(e.cible) : null;
  if (PETIT_ECRAN.matches && cible?.closest('.wf-side')) cible.scrollIntoView({ block: 'nearest', inline: 'center' });
  const visible = cible && !cible.hidden && cible.offsetParent !== null;
  const r = visible ? cible.getBoundingClientRect() : null;
  const der = tutoEtape === TUTO.length - 1;
  z.hidden = false;
  z.innerHTML = `${r && !e.centre ? `<div class="wf-tuto-trou" style="left:${r.left - 6}px;top:${r.top - 6}px;width:${r.width + 12}px;height:${r.height + 12}px"></div>` : '<div class="wf-tuto-voile"></div>'}
    <div class="wf-tuto-bulle" role="dialog" aria-live="polite">
      <div class="wf-tuto-tete">${ico(e.ico)}<b>${e.titre()}</b><span>${tutoEtape + 1}/${TUTO.length}</span></div>
      <p>${geste(e.texte())}</p>${e.liste ? e.liste() : ''}
      <div class="wf-tuto-boutons">
        <button class="wf-lien" data-act="tuto_fin">Passer</button>
        <span>${tutoEtape > 0 ? `<button class="wf-btn petit secondaire" data-act="tuto_precedent">Précédent</button>` : ''}
        <button class="wf-btn petit" data-act="${der ? 'tuto_fin' : 'tuto_suivant'}">${der ? 'Jouer !' : 'Suivant'}</button></span>
      </div>
    </div>`;
  // Bulle a cote de l'element vise (a droite, sinon en dessous), ou au centre.
  const b = z.querySelector('.wf-tuto-bulle');
  const W = innerWidth, H = innerHeight, bw = Math.min(e.large ? 480 : 380, W - 24);
  b.style.width = bw + 'px';
  const bh = b.offsetHeight; // hauteur mesuree a la largeur finale
  let x = (W - bw) / 2, y = (H - bh) / 2;
  if (r && !e.centre) {
    if (r.right + 16 + bw < W) { x = r.right + 16; y = r.top; }
    else if (r.bottom + 16 + bh < H) { x = r.left; y = r.bottom + 16; }
    else if (r.top - 16 - bh > 0) { x = r.left; y = r.top - 16 - bh; }
    else { x = r.left - 16 - bw > 0 ? r.left - 16 - bw : W - bw - 12; y = r.top; }
  }
  b.style.left = Math.max(12, Math.min(W - bw - 12, x)) + 'px';
  b.style.top = Math.max(12, Math.min(H - bh - 12, y)) + 'px';
}
window.addEventListener('resize', () => { if (tutoEtape >= 0) afficherTuto(); });

/** Vrai pays k : la nation (encore en vie) qui le dirige, s'il y en a une. */
function dirigeant(k) {
  for (const p of S.pays?.values() || []) if (p.pays_reel === k && !p.elimine) return p;
  return null;
}

/** Gisements d'un vrai pays (petrole, minerais, uranium, mineraux rares), en logos. */
const GISEMENTS = [['res-petrole', 'pétrole'], ['res-minerais', 'minerais'], ['res-uranium', 'uranium'], ['res-mineraux-rares', 'minéraux rares']];
function gisementsHtml(p, long = false) {
  const g = p.gisements || [0, 0, 0, 0];
  const l = GISEMENTS.map(([ic, nom], k) => g[k] ? `<span class="wf-gis g${k}" title="${g[k]} gisement${g[k] > 1 ? 's' : ''} de ${nom}">${ico(ic)}${long ? `${g[k]} ${nom}` : g[k]}</span>` : '').join('');
  return l || `<span class="wf-gis vide">${long ? 'Aucun gisement : misez sur les carrières et le commerce' : 'aucun gisement'}</span>`;
}

/** Carte du monde : choix du vrai pays a diriger (fondation ou refondation). */
function ouvrirChoixPays(refonder = false) {
  const d = S.defs;
  const couleur = d.couleurs[Math.floor(Math.random() * d.couleurs.length)];
  const liste = [...S.reel.pays].sort((a, b) => a.nom.localeCompare(b.nom, 'fr'));
  // Pays entierement occupes par d'autres nations : plus rien a prendre.
  const terres = new Array(256).fill(0);
  S.reel.regions.forEach((k, i) => { if (k && S.carte.proprio[i] < 0) terres[k]++; });
  const occupe = p => !terres[p.k];
  const libres = liste.filter(p => !dirigeant(p.k) && !occupe(p)).length;
  const ami = !refonder && S.ami;
  const voisins = new Set();
  if (ami) {
    liste.sort((a, b) => loinDeLAmi(a) - loinDeLAmi(b));
    liste.filter(p => !dirigeant(p.k) && !occupe(p)).slice(0, 5).forEach(p => voisins.add(p.k));
  }
  modale(`<div class="wf-modale-tete">${ico('earth-europe')}<div><h2>${refonder ? 'Reprendre un pays' : 'Choisissez votre pays'}</h2><p>Vous dirigez un vrai pays et tout son territoire, outre-mer compris, face aux autres joueurs. Un pays déjà dirigé ne peut pas être pris. ${libres} pays libres sur ${liste.length}. Les ressources sont celles du vrai pays : pétrole, minerais (fer, charbon, cuivre), uranium et minéraux rares (terres rares, or, cobalt, lithium).</p></div></div>
    ${ami ? `<div class="wf-ami">${ico('user-plus')}<div><b>${esc(ami.joueur)} vous invite.</b> Les pays libres les plus proches de ${esc(ami.nom)} sont en tête de liste. En arrivant, vous recevez ${fmt(ami.bonus[0])} crédits, ${fmt(ami.bonus[1])} minerais et ${ami.bonus[2]} d'influence.</div></div>` : ''}
    <div class="wf-form">
      <div class="wf-pays-outils"><input id="f-recherche" placeholder="Rechercher un pays (ex. : France, Japon…)" autocomplete="off">
        <select id="f-tri" aria-label="Trier les pays">${ami ? '<option value="ami">Près de votre ami</option>' : ''}<option value="nom">Trier par nom</option><option value="cases">Les plus grands</option><option value="0">Le plus de pétrole</option><option value="1">Le plus de minerais</option><option value="2">Le plus d'uranium</option><option value="3">Le plus de minéraux rares</option></select></div>
      <div class="wf-pays-liste" id="f-liste">${liste.map(p => {
        const chef = dirigeant(p.k), pris = chef || occupe(p);
        return `<button class="wf-pays-choix ${pris ? 'pris' : ''}" data-act="choisir_pays" data-k="${p.k}" data-nom="${esc(p.nom.toLowerCase())}" ${pris ? 'disabled' : ''}>
          <b>${esc(p.nom)}</b><small>${chef ? `Dirigé par ${esc(chef.joueur)}` : pris ? 'Territoire occupé' : `${p.cases} cases`}${voisins.has(p.k) ? ' · <b>près de votre ami</b>' : ''}</small>
          <span class="wf-gis-ligne">${gisementsHtml(p)}</span></button>`;
      }).join('')}</div>
      <input type="hidden" id="f-pays" value="">
      <p class="wf-pays-choisi" id="f-choisi">Aucun pays choisi.</p>
      ${refonder ? '' : `<label>Devise <small>(facultatif)</small><input id="f-devise" maxlength="80" placeholder="Ex. : Liberté, égalité, fraternité"></label>
      <label>Couleur</label>
      <div class="wf-palette">${d.couleurs.map(c => `<button class="wf-pastille ${c === couleur ? 'actif' : ''}" style="--c:${c}" data-act="choisir" data-groupe="f-couleur" data-val="${c}"></button>`).join('')}
        <input type="color" id="f-couleur" value="${couleur}"></div>
      <label>Emblème</label>
      <div class="wf-emblemes">${d.emblemes.map((e, k) => `<button class="wf-embleme ${k === 0 ? 'actif' : ''}" data-act="choisir" data-groupe="f-embleme" data-val="${e}">${ico(e)}</button>`).join('')}</div>
      <input type="hidden" id="f-embleme" value="${d.emblemes[0]}">
      <label>Spécialisation nationale</label>
      <div class="wf-spes">${d.specialisations.map((s, k) => `<button class="wf-spe ${k === 0 ? 'actif' : ''}" data-act="choisir" data-groupe="f-spe" data-val="${s.id}">${ico(s.icone)}<b>${esc(s.nom)}</b><small>${esc(s.desc)}</small></button>`).join('')}</div>
      <input type="hidden" id="f-spe" value="${d.specialisations[0].id}">`}
    </div>
    <div class="wf-boutons fin">${refonder ? '<button class="wf-btn secondaire" data-act="fermer_modale">Plus tard</button>' : `<button class="wf-btn secondaire" data-act="observer">${ico('eye')} Observer d'abord</button>`}
    <button class="wf-btn" data-act="${refonder ? 'refonder' : 'rejoindre'}">${ico('flag')} Prendre ce pays</button></div>`, { large: true });
  $('#f-tri').addEventListener('change', e => {
    const t = e.target.value, l = $('#f-liste');
    const cle = p => t === 'nom' ? 0 : t === 'ami' ? loinDeLAmi(p) : t === 'cases' ? -p.cases : -(p.gisements?.[+t] || 0);
    const tries = [...l.children].sort((a, b) => {
      const pa = S.reel.parK.get(+a.dataset.k), pb = S.reel.parK.get(+b.dataset.k);
      return cle(pa) - cle(pb) || pa.nom.localeCompare(pb.nom, 'fr');
    });
    tries.forEach(b => l.appendChild(b));
    l.scrollTop = 0;
  });
  $('#f-recherche').addEventListener('input', e => {
    const q = e.target.value.trim().toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
    document.querySelectorAll('.wf-pays-choix').forEach(b => {
      b.hidden = !!q && !b.dataset.nom.normalize('NFD').replace(/[\u0300-\u036f]/g, '').includes(q);
    });
  });
}

function ouvrirFondation() {
  if (S.reel) return ouvrirChoixPays(false);
  const d = S.defs;
  const couleur = d.couleurs[Math.floor(Math.random() * d.couleurs.length)];
  modale(`<div class="wf-modale-tete">${ico('flag')}<div><h2>Fonder votre nation</h2><p>Choisissez l'identité du pays que vous allez diriger. Sa capitale apparaîtra sur des terres libres.</p></div></div>
    <div class="wf-form">
      <label>Nom de la nation<input id="f-nom" maxlength="28" placeholder="Ex. : République de Valdor"></label>
      <label>Devise <small>(facultatif)</small><input id="f-devise" maxlength="80" placeholder="Ex. : Unité, travail, grandeur"></label>
      <label>Couleur</label>
      <div class="wf-palette">${d.couleurs.map(c => `<button class="wf-pastille ${c === couleur ? 'actif' : ''}" style="--c:${c}" data-act="choisir" data-groupe="f-couleur" data-val="${c}"></button>`).join('')}
        <input type="color" id="f-couleur" value="${couleur}"></div>
      <label>Emblème</label>
      <div class="wf-emblemes">${d.emblemes.map((e, k) => `<button class="wf-embleme ${k === 0 ? 'actif' : ''}" data-act="choisir" data-groupe="f-embleme" data-val="${e}">${ico(e)}</button>`).join('')}</div>
      <input type="hidden" id="f-embleme" value="${d.emblemes[0]}">
      <label>Spécialisation nationale</label>
      <div class="wf-spes">${d.specialisations.map((s, k) => `<button class="wf-spe ${k === 0 ? 'actif' : ''}" data-act="choisir" data-groupe="f-spe" data-val="${s.id}">${ico(s.icone)}<b>${esc(s.nom)}</b><small>${esc(s.desc)}</small></button>`).join('')}</div>
      <input type="hidden" id="f-spe" value="${d.specialisations[0].id}">
    </div>
    <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="observer">${ico('eye')} Observer d'abord</button>
    <button class="wf-btn" data-act="rejoindre">${ico('flag')} Fonder ma nation</button></div>`, { large: true });
}

function ouvrirAneantie() {
  if (S.reel) {
    modale(`<div class="wf-modale-tete">${ico('skull')}<div><h2>Votre pays a été anéanti</h2><p>Son dernier territoire est tombé. Vous pouvez reprendre un pays libre : vos technologies sont perdues.</p></div></div>
      <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Plus tard</button><button class="wf-btn" data-act="choisir_reprise">${ico('earth-europe')} Choisir un pays</button></div>`);
    return;
  }
  modale(`<div class="wf-modale-tete">${ico('skull')}<div><h2>Votre nation a été anéantie</h2><p>Sa dernière province est tombée. Vous pouvez la refonder sur des terres libres : vos technologies sont perdues, mais pas votre nom.</p></div></div>
    <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Plus tard</button><button class="wf-btn" data-act="refonder">${ico('seedling')} Refonder</button></div>`);
}

// ══════════════════════════════════════════════════════════════════
// Actions (delegation)
// ══════════════════════════════════════════════════════════════════
const val = id => document.getElementById(id)?.value ?? '';
const selA = () => S.armees.find(x => x.id === S.selArmee);

const ACTIONS = {
  general_nommer: d => agir('general_nommer', { style: d.style, nom: $('#general-nom')?.value || '' }).then(r => { const c = $('#general-nom'); if (r.ok && c) c.value = ''; }),
  general_front: d => agir('general_front', { id: +d.id, front: +d.front }),
  general_renvoyer: d => confirmer('Mettre ce général à la retraite ?', `${esc(d.nom)} quitte l'armée avec toute son expérience.`, 'Mettre à la retraite', () => agir('general_renvoyer', { id: +d.id }), true),
  satellite_lancer: d => agir('satellite_lancer', { genre: d.genre, ...(d.genre === 'observation' ? { pays: +$('#sat-cible').value } : {}) }),
  satellite_viser: d => agir('satellite_viser', { id: +d.id, pays: +$('#sat-vise-' + d.id).value }),
  satellites_voir: () => { ouvrirPanneau('armee', { garder: true }); setTimeout(() => $('#wf-satellites')?.scrollIntoView({ block: 'start' }), 60); },
  blocus_form: d => {
    const n = nbNavires(S), p = S.pays.get(+d.pays);
    modaleOk = () => agir('blocus', { pays: +d.pays, part: +$('#blocus-part').value });
    modale(`<div class="wf-modale-tete">${ico('anchor')}<h2>Bloquer les ports : ${esc(p?.nom || '?')}</h2></div>
      <p>Votre flotte se poste devant ses côtes : ses accords commerciaux ne rapportent plus rien, le marché lui coûte 25 % de plus, il ne peut plus débarquer. Elle combat d'abord la flotte restée au port. Vos navires engagés ne protègent plus vos côtes.</p>
      <div class="wf-form"><label>Navires envoyés<select id="blocus-part">${[1, 0.75, 0.5, 0.25].map(f => `<option value="${f}">${Math.ceil(n * f)} sur ${n}</option>`).join('')}</select></label></div>
      <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Annuler</button><button class="wf-btn danger" data-act="modale_ok">Envoyer la flotte</button></div>`);
  },
  blocus_lever: d => agir('blocus_lever', { pays: +d.pays }),
  blocus_briser: d => agir('blocus_briser', { pays: +d.pays }),
  ouvrir: d => { if (d.prod) S.prodCase = +d.prod; ouvrirPanneau(d.panneau, { canal: d.canal, garder: !!(d.prod || d.canal) }); },
  fermer_panneau: () => ouvrirPanneau('carte'),
  voir: d => { const i = +d.case; S.carte.centrerSur(i); choisirCase(i); },
  deselection: () => { choisirArmee(null); choisirCase(null); },
  fonder: () => ouvrirFondation(),
  observer: () => { sessionStorage.setItem('wf-fondation-vue', '1'); fermerModale(); },
  fermer_modale: () => fermerModale(),
  // Lire les champs AVANT de fermer : fermerModale() vide la fenetre, et
  // modaleOk lirait alors des champs disparus (tout a 0). On ne ferme pas
  // si modaleOk a ouvert une autre fenetre (confirmation).
  modale_ok: () => {
    const f = modaleOk;
    const avant = $('#wf-modale').firstElementChild;
    if (f) f();
    if ($('#wf-modale').firstElementChild === avant) fermerModale();
  },
  choisir: (d, el) => {
    el.parentElement.querySelectorAll('.actif').forEach(x => x.classList.remove('actif'));
    el.classList.add('actif');
    const i = document.getElementById(d.groupe);
    if (i) i.value = d.val;
  },
  rejoindre: async () => {
    if (S.reel && !val('f-pays')) { toast('Choisissez d\'abord un pays dans la liste.', 'err'); return; }
    const r = await agir('rejoindre', { nom: val('f-nom'), devise: val('f-devise'), couleur: val('f-couleur'), embleme: val('f-embleme'), spe: val('f-spe'), pays_reel: +val('f-pays') || undefined, ami: S.ami?.code });
    if (r.ok) {
      S.ami = null;
      try { localStorage.removeItem('wf-ami'); } catch {}
      fermerModale();
      setTimeout(() => { if (S.moi) S.carte.centrerSur(S.moi.capitale, 30); lancerTuto(); }, 600);
    }
  },
  refonder: async () => {
    if (S.reel && !val('f-pays')) { toast('Choisissez d\'abord un pays dans la liste.', 'err'); return; }
    const r = await agir('refonder', S.reel ? { pays_reel: +val('f-pays') } : {});
    if (r.ok) { fermerModale(); setTimeout(() => S.moi && S.carte.centrerSur(S.moi.capitale, 24), 300); }
  },
  choisir_reprise: () => ouvrirChoixPays(true),
  tuto: () => lancerTuto(true),
  tuto_suivant: () => etapeTuto(+1),
  tuto_precedent: () => etapeTuto(-1),
  tuto_fin: () => finTuto(),
  objectifs_replier: () => { S.objReduit = !S.objReduit; try { localStorage.setItem('wf-obj-reduit', S.objReduit ? '1' : ''); } catch (x) {} majObjectifs(); },
  choisir_pays: (d, el) => {
    document.querySelectorAll('.wf-pays-choix.actif').forEach(x => x.classList.remove('actif'));
    el.classList.add('actif');
    $('#f-pays').value = d.k;
    const p = S.reel.parK.get(+d.k);
    $('#f-choisi').innerHTML = `${ico('flag')} <span><b>${esc(p.nom)}</b> : ${p.cases} cases, capitale et tout le territoire.<br><span class="wf-gis-ligne">${gisementsHtml(p, true)}</span></span>`;
    if (p.capitale != null) S.carte.centrerSur(p.capitale, 40);
  },
  profil: () => agir('profil', { devise: val('profil-devise'), couleur: val('profil-couleur'), embleme: val('profil-embleme') }),

  construire: d => agir('construire', { case: +d.case, bat: d.bat }),
  ameliorer: d => agir('ameliorer', { case: +d.case }),
  demolir: d => confirmer('Démolir ce bâtiment ?', 'Le bâtiment sera détruit sans remboursement.', 'Démolir', () => agir('demolir', { case: +d.case }), true),
  annuler_chantier: d => agir('annuler_chantier', { id: +d.id }),
  etendre: d => envoyerTroupes(+d.case),
  infos_case: d => choisirCase(+d.case),
  // Tir direct depuis le menu radial de la case visee (sans choisir la cible apres).
  tirer_ici: d => {
    // Le serveur choisit le lanceur a portee le plus proche.
    if (d.genre === 'missile_nucleaire' || d.ogive === 'nucleaire') lancerNucleaire({ id: 0 }, d.genre, +d.case);
    else agir('missile', { genre: d.genre, cible: +d.case, ogive: d.ogive || 'conventionnelle' });
  },
  deployer: d => agir('deployer', { lanceur: d.lanceur, case: +d.case }),
  replier: d => agir('replier', { id: +d.id }),
  raid_ici: d => agir('mission', { cible: +d.case }),
  arme_ici: d => {
    const cible = S.pays.get(S.carte.proprio[+d.case]);
    confirmer(`${ico('circle')} Lancer la ${esc(nomObjet(S, d.objet).toLowerCase())} ?`,
      `Vous allez frapper <b>${esc(cible?.nom || 'cette zone')}</b> depuis votre silo. Rien ne peut l'intercepter. Cette décision est irréversible.`,
      'Lancer', () => agir('arme_speciale', { objet: d.objet, cible: +d.case }), true);
  },
  rappeler: d => agir('rappeler', { id: +d.id }),
  // Population : recrutement, natalite, revoltes.
  recruter: () => agir('recruter', { n: Math.floor(+val('pop-recruter') || 0) }),
  demobiliser: () => agir('demobiliser', { n: Math.floor(+val('pop-demob') || 0) }),
  recrut_auto: (d, el) => agir('recrutement_auto', { actif: el.checked }),
  // ── Batailles ──
  bataille_ouvrir: d => { S.bataille = +d.id; majBataille(true); },
  bataille_fermer: () => { S.bataille = null; majBataille(true); },
  bataille_suivante: () => {
    const l = batailles(S);
    const k = l.findIndex(a => a.id === S.bataille);
    S.bataille = l.length ? l[(k + 1) % l.length].id : null;
    majBataille(true);
  },
  front: d => agir('front', { id: +d.id, op: d.op, posture: d.posture }),
  front_n: d => {
    const n = +($('#front-n-' + d.id)?.value || 0);
    agir('front', { id: +d.id, op: d.op, n });
  },
  front_mat_choix: d => { S.bataillesMat[d.id] = !S.bataillesMat[d.id]; majBataille(true); },
  front_materiel: async d => {
    const materiel = {};
    document.querySelectorAll('#wf-bataille [data-mat]').forEach(i => { const n = Math.max(0, Math.floor(+i.value || 0)); if (n) materiel[i.dataset.mat] = n; });
    const r = await agir('front', { id: +d.id, op: 'materiel', materiel });
    if (r.ok) { S.bataillesMat[d.id] = false; majBataille(true); }
  },
  entrainement: d => agir('entrainement', { programme: +d.n }),
  former_qualif: d => agir('former_qualif', { qualif: d.id, n: +($('#qual-' + d.id)?.value || 0) }),
  parachuter: d => agir('parachuter', { case: +d.case, n: +d.n }),
  defense_part: () => agir('defense_part', { part: +($('#def-part')?.value ?? 50) / 100 }),
  revolte_auto: d => agir('ordre_revolte', { revolte: +d.id, op: 'auto' }),
  revolte_retrait: d => agir('ordre_revolte', { revolte: +d.id, op: 'retrait', n: +($('#rev-' + d.id)?.value || 0) }),
  notif_attaque: async (d, el) => {
    const voulu = el.checked;
    if (voulu && typeof Notification !== 'undefined' && Notification.permission === 'default') {
      try { await Notification.requestPermission(); } catch (x) {}
    }
    S.params.notifAttaque = voulu && typeof Notification !== 'undefined' && Notification.permission === 'granted';
    sauverParams();
    if (voulu && !S.params.notifAttaque) toast('Notifications refusées par le navigateur.', 'alerte', 'bell-slash');
    majPanneau(true);
  },
  notif_ferme: async (d, el) => {
    const voulu = el.checked;
    if (voulu && Notification.permission === 'default') { try { await Notification.requestPermission(); } catch (x) {} }
    S.params.push = false;
    if (voulu && Notification.permission !== 'granted') toast('Notifications refusées par le navigateur.', 'alerte', 'bell-slash');
    else try {
      if (voulu) { await activerPush(); S.params.push = true; toast('Alertes activées sur cet appareil.', 'ok', 'bell'); } else await couperPush();
    } catch (x) { toast('Impossible d\'activer les alertes jeu fermé sur ce navigateur.', 'err'); }
    sauverParams();
    majPanneau(true);
  },
  son_option: (d, el) => { optionSon(d.k, el.checked); majPanneau(true); },
  son_essai: () => { son('construction'); setTimeout(() => son('explosion', 0.8), 1500); setTimeout(() => son('alerte'), 2900); },
  gazette_page: d => { S.gazettePage = +d.k; majPanneau(true); $('#wf-panneau-corps').scrollTop = 0; },
  fiche: async d => {
    const id = +d.pays;
    S.fiche = { id };
    ouvrirPanneau('fiche', { garder: true });
    const [f, moi] = await Promise.all([chargerFiche(id), S.moi && S.moi.id !== id ? chargerFiche(S.moi.id) : null]);
    if (S.fiche?.id !== id) return;
    S.fiche = f ? { id, d: f, moi } : { id, erreur: true };
    majPanneau(true);
  },
  copier: async d => {
    try { await navigator.clipboard.writeText(d.texte); toast('Lien copié.', 'ok', 'link'); }
    catch { toast('Copie impossible : sélectionnez le lien à la main.', 'err'); }
  },
  partager: async d => {
    if (TACTILE && navigator.share) { try { await navigator.share({ title: 'WFront', text: 'Viens jouer à WFront avec moi !', url: d.texte }); } catch {} return; }
    ACTIONS.copier(d);
  },
  langue: d => { if (d.langue !== LANGUE) choisirLangue(d.langue); },
  notif_essai: () => S.params.push ? poster('api/push/essai').then(r => toast(r.ok ? 'Notification envoyée : elle arrive dans quelques secondes.' : 'Envoi impossible.', r.ok ? 'ok' : 'err')).catch(() => {}) : notifierAttaque({ texte: 'Ceci est un essai : vous serez prévenu ainsi quand on vous attaque.', case: S.moi ? S.moi.capitale : null }, true),
  natalite: () => agir('natalite', { prime: +val('pop-prime') || 0 }),
  tva: () => agir('tva', { taux: (+val('tva-taux') || 0) / 100 }),
  pop_qte: d => { const i = document.getElementById(d.champ); if (i) i.value = d.v; },
  reprimer: d => agir('reprimer', { revolte: +d.id, troupes: Math.floor(+val('rev-' + d.id) || 0) }),
  fab_onglet: d => { S.fabOnglet = d.onglet; majPanneau(true); },
  fab_element: d => { S.qteRaf = Math.max(1, Math.min(1000, +val('qte-raf') || S.qteRaf || 10)); S.fabElement = d.objet; majPanneau(true); },
  fab_niveau: d => { S.qteFab = Math.max(1, Math.min(1000, +val('qte-fab') || S.qteFab || 1)); S.fabNiveau = +d.niveau; majPanneau(true); },
  fab_qte: d => { if (d.champ === 'qte-raf') S.qteRaf = +d.v; else S.qteFab = +d.v; const i = document.getElementById(d.champ); if (i) i.value = d.v; majPanneau(true); },
  raffiner: d => {
    S.qteRaf = Math.max(1, Math.min(1000, +val('qte-raf') || 1));
    S.rafCible = +val('raf-cible') || 0;
    agir('raffiner', { objet: d.objet, qte: S.qteRaf, auto: !!S.rafAuto, cible: S.rafCible });
  },
  fab_auto: (d, el) => { S[d.cle] = el.checked; majPanneau(true); },
  regler_fab: (d, el) => {
    if (d.champ === 'auto') agir('regler_fabrication', { id: +d.id, auto: el.checked });
    else agir('regler_fabrication', { id: +d.id, qte: Math.max(1, +val('lot-' + d.id) || 1), cible: +val('cible-' + d.id) || 0 });
  },
  admin_paix: () => confirmer('Paix mondiale ?', 'Toutes les guerres s\'arrêtent immédiatement.', 'Imposer la paix', () => agir('admin_paix_mondiale')),
  admin_carte: () => confirmer('Générer une nouvelle carte ?', 'Le monde actuel est effacé : toutes les nations disparaissent et chacun doit refonder la sienne. Irréversible.', 'Nouvelle carte', () => agir('admin_nouvelle_carte'), true),
  admin_moi: () => agir('dev_tout'),
  admin_maj_verifier: () => majVerifier(),
  admin_maj_lancer: () => confirmer('Mettre à jour WFront ?',
    `${(S.maj && S.maj.nouveautes || []).length} changement(s) de GitHub vont être installés. Le jeu se compile (quelques minutes) puis redémarre : la partie est sauvegardée et chacun est reconnecté. Retour automatique à l'ancienne version si la nouvelle ne démarre pas.`,
    'Mettre à jour', majLancer, true),
  admin_donner_form: d => {
    const p = S.pays.get(+d.pays);
    const idx = [0, 2, 5, 4, 3];
    modaleOk = () => agir('admin_donner', {
      pays: +d.pays,
      res: S.defs.ressources.map((_, i) => idx.includes(i) ? +val('ad-' + i) || 0 : 0),
      troupes: +val('ad-troupes') || 0,
      elements: +val('ad-elements') || 0,
      objet: (() => { const t = val('ad-objet').trim().toLowerCase(); const o = [...S.defs.elements, ...S.defs.produits].find(x => x.id.toLowerCase() === t || x.nom.toLowerCase() === t); return o ? o.id : ''; })(),
      qte: +val('ad-objet-qte') || 0,
      techs: !!document.getElementById('ad-techs')?.checked,
      unite: val('ad-unite'),
      unites_qte: +val('ad-unite-qte') || 0,
    });
    modale(`<div class="wf-modale-tete">${ico('gift')}<h2>Donner à ${esc(p?.nom)}</h2></div>
      <div class="wf-form grille2">${idx.map(i => { const r = S.defs.ressources[i]; return `<label>${ico(r.icone, '', `color:${r.couleur}`)} ${esc(r.nom)}<input type="number" id="ad-${i}" value="0"></label>`; }).join('')}
        <label>${ico('person-military-rifle')} Troupes<input type="number" id="ad-troupes" value="0"></label>
        <label>${ico('atom')} De chaque élément<input type="number" id="ad-elements" value="0"></label>
        <label>${ico('box')} Un élément ou un produit précis<input id="ad-objet" list="ad-objets" placeholder="ex. Fe, acier, trou noir"></label>
        <label>Quantité<input type="number" id="ad-objet-qte" value="10"></label>
        <label>${ico('person-military-rifle')} Unités (à la capitale)<select id="ad-unite"><option value="">—</option>${S.defs.unites.map(u => `<option value="${u.id}">${esc(u.nom)}</option>`).join('')}</select></label>
        <label>Nombre d'unités<input type="number" id="ad-unite-qte" value="10"></label>
        <label class="wf-ligne-form"><input type="checkbox" id="ad-techs"> Toutes les technologies et améliorations</label></div>
      <datalist id="ad-objets">${[...S.defs.elements, ...S.defs.produits].map(o => `<option value="${esc(o.nom)}">`).join('')}</datalist>
      <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Annuler</button><button class="wf-btn" data-act="modale_ok">${ico('gift')} Donner</button></div>`);
  },
  admin_protection_form: d => {
    const p = S.pays.get(+d.pays);
    modaleOk = () => agir('admin_protection', { pays: +d.pays, minutes: +val('ap-min') || 0 });
    modale(`<div class="wf-modale-tete">${ico('shield-halved')}<h2>Protection de ${esc(p?.nom)}</h2></div>
      <p>Pendant la protection, personne ne peut lui déclarer la guerre ni l'attaquer. 0 = lever la protection.</p>
      <div class="wf-form"><label>Minutes<input type="number" id="ap-min" min="0" value="60"></label></div>
      <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Annuler</button><button class="wf-btn" data-act="modale_ok">Appliquer</button></div>`);
  },
  fabriquer: d => { S.qteFab = Math.max(1, Math.min(1000, +val('qte-fab') || 1)); agir('fabriquer', { objet: d.objet, qte: S.qteFab }); },
  annuler_fab: d => agir('annuler_fabrication', { id: +d.id }),
  vendre_objet: d => agir('vendre_objet', { objet: d.objet, qte: +d.qte || 1 }),
  ordre_special: d => demarrerOrdreSpecial(d.objet),
  acheter_plan: d => agir('acheter_plan', { plan: d.plan }),
  branche_plans: d => { S.branchePlans = d.branche; majPanneau(true); },
  reduire_insp: () => { S.inspReduit = !S.inspReduit; memoriserHud(); majInspecteur(true); },
  reduire_troupes: () => { S.troupesReduit = !S.troupesReduit; memoriserHud(); appliquerHud(); },
  reduire_menu: () => { S.menuReduit = !S.menuReduit; memoriserHud(); appliquerHud(); },
  // Table de fabrication
  table_pas: d => { S.tablePas = +d.v; majPanneau(true); },
  table_poser: d => {
    S.table ??= [];
    const c = S.table.find(x => x.id === d.objet);
    const dispo = (S.defs.index_minerais?.[d.objet] != null ? S.moi.res[S.defs.index_minerais[d.objet]] : S.moi.stock?.[d.objet] || 0) - (c?.q || 0);
    const n = Math.min(S.tablePas || 1, Math.floor(dispo + 1e-6));
    if (n < 1) return;
    if (c) c.q += n;
    else if (S.table.length >= 9) { toast('La table est pleine (9 cases).', 'err'); return; }
    else S.table.push({ id: d.objet, q: n });
    majPanneau(true);
  },
  table_retirer: d => {
    const c = S.table?.[+d.k];
    if (!c) return;
    c.q -= Math.min(c.q, S.tablePas || 1);
    if (c.q <= 0) S.table.splice(+d.k, 1);
    majPanneau(true);
  },
  table_vider: () => { S.table = []; majPanneau(true); },
  cat_construire: d => { S.catConstruire = d.cat; majInspecteur(true); },
  fab_direct: d => { S.qteFab = Math.max(1, Math.min(1000, +val('qte-fab') || 1)); agir('fabriquer', { objet: d.objet, qte: S.qteFab }); },
  commander: d => agir('fabriquer_chaine', { objet: d.objet, qte: Math.max(1, +d.q || 1) }),
  fab_chaine: d => { S.qteFab = Math.max(1, Math.min(1000, +val('qte-fab') || 1)); agir('fabriquer_chaine', { objet: d.objet, qte: S.qteFab }); },
  acheter_objet: d => { S.marcheQte = Math.max(1, Math.min(1000, +val('marche-qte') || 1)); agir('acheter_objet', { objet: d.objet, qte: S.marcheQte }); },
  vendre_marche: d => {
    S.marcheQte = Math.max(1, Math.min(1000, +val('marche-qte') || 1));
    const n = Math.min(S.marcheQte, Math.floor(S.moi?.stock?.[d.objet] || 0));
    if (n >= 1) agir('vendre_objet', { objet: d.objet, qte: n });
  },
  table_remplir: d => {
    const p = S.defs.produits.find(x => x.id === d.objet);
    if (p) { S.table = p.entrees.map(([id, n]) => ({ id, q: n })); majPanneau(true); }
  },
  table_fabriquer: async () => {
    const t = recetteDeTable(S);
    if (!t) return;
    S.fabCible = +val('fab-cible') || 0;
    const r = await agir('fabriquer', { objet: t.p.id, qte: t.k, auto: !!S.fabAuto, cible: S.fabCible });
    if (r.ok) { S.table = []; majPanneau(true); }
  },
  rechercher: d => agir('rechercher', { tech: d.tech }),
  annuler_recherche: d => agir('annuler_recherche', { tech: d.tech }),
  branche: d => { S.brancheRecherche = d.branche; majPanneau(true); majInspecteur(true); },
  produire: d => agir('produire', { case: +d.case, unite: d.unite, qte: d.qte ? Math.max(1, Math.min(50, +d.qte)) : Math.max(1, Math.min(50, +val(d.champ || 'qte-' + d.unite) || 1)) }),
  annuler_production: d => agir('annuler_production', { id: +d.id }),
  prod_case: d => { S.prodCase = +d.case; majPanneau(true); },

  sel_armee: d => {
    const a = S.armees.find(x => x.id === +d.armee);
    if (!a) return;
    choisirArmee(a.id);
    choisirCase(a.case);
    S.carte.centrerSur(a.case);
  },
  ordre: d => { const a = d.armee ? S.armees.find(x => x.id === Number(d.armee)) : selA(); if (a) demarrerOrdre(d.type, a, d.genre); },
  annuler_ordre: () => annulerOrdre(),
  arreter: () => { const a = selA(); if (a) agir('arreter', { armee: a.id }); },
  fusionner: d => { const a = selA(); if (a) agir('fusionner', { armee: a.id, avec: +d.avec }); },
  dissoudre: () => { const a = selA(); if (a) confirmer('Démobiliser cette armée ?', `${esc(a.nom)} sera dissoute définitivement.`, 'Démobiliser', () => agir('dissoudre', { armee: a.id }), true); },
  renommer_form: () => {
    const a = selA(); if (!a) return;
    modaleOk = () => agir('renommer_armee', { armee: a.id, nom: val('r-nom') });
    modale(`<div class="wf-modale-tete">${ico('pen')}<h2>Renommer</h2></div><div class="wf-form"><input id="r-nom" maxlength="32" value="${esc(a.nom)}"></div>
      <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Annuler</button><button class="wf-btn" data-act="modale_ok">Renommer</button></div>`);
  },
  scinder_form: () => {
    const a = selA(); if (!a) return;
    modaleOk = () => {
      const unites = {};
      for (const k of Object.keys(a.unites)) { const n = +val('s-' + k) || 0; if (n > 0) unites[k] = n; }
      agir('scinder', { armee: a.id, unites });
    };
    modale(`<div class="wf-modale-tete">${ico('code-branch')}<h2>Scinder ${esc(a.nom)}</h2></div><p>Unités qui formeront la nouvelle armée :</p>
      <div class="wf-form">${Object.entries(a.unites).map(([k, n]) => { const u = S.defs.unites.find(x => x.id === k); return `<label class="wf-ligne-form">${ico(u.icone)} ${esc(u.nom)} <small>(${n})</small><input type="number" id="s-${k}" min="0" max="${n}" value="${Math.floor(n / 2)}" class="wf-qte"></label>`; }).join('')}</div>
      <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Annuler</button><button class="wf-btn" data-act="modale_ok">Scinder</button></div>`);
  },

  guerre: d => {
    const p = S.pays.get(+d.pays);
    const bloc = p?.bloc != null ? S.blocs.get(p.bloc) : null;
    const suz = S.pays.get(suzerainDe(S, p?.id)), moi = S.pays.get(S.moi?.id);
    const geant = p && moi && moi.score >= 3 * Math.max(1, p.score);
    confirmer(`${ico('burst')} Déclarer la guerre à ${esc(p?.nom)} ?`,
      `Coût : 10 d'influence. Votre propre protection de nouveau venu prend fin.${bloc ? `<br><b>${esc(p.nom)} appartient au bloc ${esc(bloc.nom)} : ses ${bloc.membres.length - 1} alliés entreront aussi en guerre contre vous.</b>` : ''}${suz ? `<br><b>${esc(p.nom)} est vassal de ${esc(suz.nom)}, qui entrera en guerre contre vous.</b>` : ''}${geant ? `<br><b>Ce pays est bien plus petit que le vôtre : le monde vous condamnera (−40 d'influence, −12 points d'opinion pendant deux jours).</b>` : ''}`,
      'Déclarer la guerre', () => agir('guerre', { pays: +d.pays }), true);
  },
  onglet_strat: d => { S[d.cle] = d.onglet; majPanneau(true); $('#wf-panneau-corps').scrollTop = 0; },
  ouvrir_onglet: d => { S[d.cle] = d.onglet; ouvrirPanneau(d.panneau, { garder: true }); },
  decision_voir: () => {
    const x = S.moi?.choix?.decision;
    if (x) modale(`<div class="wf-modale-tete">${ico(x.icone)}<h2>${esc(x.titre)}</h2></div>${contenuDecision(S)}`);
  },
  decider: async d => { fermerModale(); const r = await agir('decider', { id: d.id, k: +d.k }, true); if (r.ok) toast(r.msg, 'ok', 'scale-balanced'); },
  politique: d => agir('politique', { id: d.id }),
  ambition: d => agir('ambition', { id: d.id }),
  mission_prime: d => agir('mission_prime', { k: +d.k }),
  mission_changer: d => agir('mission_changer', { k: +d.k }),
  accord_rompre: d => agir('accord_rompre', { pays: +d.pays }),
  embargo: d => agir('embargo', { pays: +d.pays }),
  resolution: d => agir('resolution', { id: d.id, pays: d.champ ? +val(d.champ) : undefined }),
  voter: d => agir('voter', { pour: d.pour === '1' }),
  projet: d => agir('projet', { id: d.id, part: +d.part }),
  projet_abandonner: d => confirmer('Abandonner ce grand projet ?', 'Vous récupérez 70 % de ce que vous y avez mis.', 'Abandonner', () => agir('projet_abandonner', { id: d.id }), true),
  vassal_liberer: d => confirmer('Libérer ce vassal ?', 'Il ne vous versera plus de tribut et ne vous suivra plus en guerre.', 'Libérer', () => agir('vassal_liberer', { pays: +d.pays })),
  vassal_racheter: () => confirmer('Racheter votre liberté ?', `La rançon est versée à votre suzerain : ${fmt(S.moi?.rancon || 0)} crédits. Une trêve de 24 h commence.`, 'Payer la rançon', () => agir('vassal_racheter')),
  vassal_revolte: () => confirmer('Proclamer votre indépendance ?', 'Vous redevenez libre tout de suite, et la guerre contre votre suzerain reprend.', 'Se révolter', () => agir('vassal_revolte'), true),
  paix_form: d => {
    const p = S.pays.get(+d.pays);
    const libre = suzerainDe(S, S.moi?.id) == null && suzerainDe(S, p?.id) == null;
    modaleOk = () => agir('proposer', { pays: +d.pays, genre: 'paix', clause: val('paix-clause'), montant: +val('paix-montant') || 0 });
    modale(`<div class="wf-modale-tete">${ico('dove')}<h2>Paix avec ${esc(p?.nom)}</h2></div><p>L'offre est envoyée, l'autre pays accepte ou refuse. La paix est suivie d'une trêve de 24 heures.</p>
      <div class="wf-form"><label>Conditions<select id="paix-clause">
        <option value="blanche">Paix blanche : chacun garde ce qu'il a pris</option>
        <option value="exige">Il me verse des réparations</option>
        <option value="paie">Je lui verse des réparations</option>
        <option value="recupere">Il me rend mes provinces d'origine</option>
        <option value="rend">Je lui rends ses provinces d'origine</option>
        ${libre ? `<option value="vassalise">Il capitule et devient mon vassal (10 % de ses crédits)</option>
        <option value="soumet">Je capitule et deviens son vassal</option>` : ''}</select></label>
        <label>Montant des réparations <small>(crédits, si vous en demandez ou en offrez)</small><input type="number" id="paix-montant" min="0" step="100" value="10000"></label></div>
      <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Annuler</button><button class="wf-btn" data-act="modale_ok">${ico('paper-plane')} Envoyer l'offre</button></div>`);
  },
  proposer: d => agir('proposer', { pays: +d.pays, genre: d.genre }),
  repondre: d => agir('repondre', { pays: +d.pays, genre: d.genre, accepte: d.accepte === '1' }),
  espion: d => agir('espionnage', { pays: +d.pays, op: d.op }),
  aide_form: d => {
    const p = S.pays.get(+d.pays);
    modaleOk = () => agir('aide', { pays: +d.pays, res: S.defs.ressources.map((_, i) => +val('aide-' + i) || 0) });
    modale(`<div class="wf-modale-tete">${ico('box-open')}<h2>Envoyer une aide à ${esc(p?.nom)}</h2></div><p>5 % des ressources sont perdues pendant le transport.</p>
      <div class="wf-form grille2">${S.defs.ressources.map((r, i) => r.id === 'nourriture' ? '' : `<label>${ico(r.icone, '', `color:${r.couleur}`)} ${esc(r.nom)} <small>(${fmt(S.moi?.res[i])})</small><input type="number" id="aide-${i}" min="0" value="0"></label>`).join('')}</div>
      <div class="wf-boutons fin"><button class="wf-btn secondaire" data-act="fermer_modale">Annuler</button><button class="wf-btn" data-act="modale_ok">${ico('paper-plane')} Envoyer</button></div>`);
  },

  bloc_creer: () => agir('bloc_creer', { nom: val('bloc-nom'), sigle: val('bloc-sigle'), couleur: val('bloc-couleur'), charte: val('bloc-charte-new') }),
  bloc_postuler: d => agir('bloc_postuler', { bloc: +d.bloc }),
  bloc_accepter: d => agir('bloc_accepter', { pays: +d.pays }),
  bloc_refuser: d => agir('bloc_refuser', { pays: +d.pays }),
  bloc_inviter: d => agir('bloc_inviter', { pays: +d.pays }),
  bloc_exclure: d => confirmer('Exclure ce membre ?', `${esc(S.pays.get(+d.pays)?.nom)} quittera le bloc.`, 'Exclure', () => agir('bloc_exclure', { pays: +d.pays }), true),
  bloc_chef: d => confirmer('Transmettre la direction ?', `${esc(S.pays.get(+d.pays)?.nom)} dirigera désormais le bloc.`, 'Transmettre', () => agir('bloc_chef', { pays: +d.pays })),
  bloc_quitter: () => confirmer('Quitter le bloc ?', 'Vous perdrez la vision partagée et la défense collective.', 'Quitter', () => agir('bloc_quitter'), true),
  bloc_charte: () => agir('bloc_charte', { charte: val('bloc-charte') }),
  bloc_don: () => agir('bloc_don', { montant: +val('bloc-don') || 0 }),
  bloc_verser: d => agir('bloc_verser', { pays: +d.pays, montant: +val('verser-' + d.pays) || 0 }),

  marche: d => agir('marche', { res: +d.res, sens: d.sens, qte: +val(d.champ || 'marche-' + d.res) || 0 }),
  acheter_unite: d => agir('marche', { genre: 'unite', unite: d.unite, qte: Math.max(1, Math.min(20, +val(d.champ) || 1)) }),
  vendre_unite: d => agir('marche', { genre: 'vendre_unite', unite: d.unite, qte: Math.max(1, +val(d.champ) || 1) }),
  vendre_service: d => agir('marche', { genre: 'vendre_service', service: d.service, qte: Math.max(1, +val(d.champ) || 1) }),
  acheter_service: d => agir('marche', { genre: 'service', service: d.service, qte: Math.max(1, +val(d.champ) || 1) }),
  onglet_marche: d => { S.ongletMarche = d.onglet; majPanneau(true); },
  categorie: d => { S.categorie = d.cat; majPanneau(true); },
  filtre_journal: d => { S.filtreJournal = d.f; majPanneau(true); },
  canal: d => { S.canal = d.canal; majPanneau(true); },

  admin_annonce: () => agir('admin_annonce', { texte: val('admin-annonce') }),
  admin_supprimer: d => confirmer('Supprimer cette nation ?', `${esc(S.pays.get(+d.pays)?.nom)} et tout son territoire disparaîtront définitivement.`, 'Supprimer', () => agir('admin_supprimer_pays', { pays: +d.pays }), true),
};

document.addEventListener('click', e => {
  const el = e.target.closest('[data-act]');
  if (!el || el.disabled) return;
  const f = ACTIONS[el.dataset.act];
  if (!f) return;
  e.preventDefault();
  f(el.dataset, el);
});

document.addEventListener('submit', e => {
  const f = e.target.closest('[data-form="chat"]');
  if (!f) return;
  e.preventDefault();
  const i = $('#chat-texte');
  const t = i.value.trim();
  if (!t) return;
  agir('chat', { canal: S.canal, texte: t }, true).then(r => { if (r.ok) i.value = ''; });
});

$('#wf-modale').addEventListener('click', e => {
  if (e.target.id === 'wf-modale' && e.currentTarget.dataset.fermable === '1') fermerModale();
});

// Champs de recherche des panneaux : filtrage immediat des lignes.
// Le panneau est redessine avec le filtre, puis le champ retrouve le focus
// et la position du curseur (on peut taper sans interruption).
document.addEventListener('input', e => {
  const f = e.target.closest('[data-filtre]');
  if (!f) return;
  S[f.dataset.filtre] = f.value;
  const id = f.id, pos = f.selectionStart;
  majPanneau(true);
  const n = document.getElementById(id);
  if (n) { n.focus(); try { n.setSelectionRange(pos, pos); } catch (x) {} }
});

// Campagne de natalite : apercu en direct du curseur de prime.
document.addEventListener('input', e => {
  if (e.target.id === 'def-part') {
    const o = document.getElementById('def-part-val'); if (o) o.textContent = e.target.value + ' %';
    return;
  }
  if (e.target.id === 'tva-taux') {
    const v = +e.target.value;
    const o = document.getElementById('tva-val'); if (o) o.textContent = v + ' %';
    const a = document.getElementById('tva-apercu'); if (a) a.innerHTML = apercuTva(S, v);
    return;
  }
  if (e.target.id === 'son-volume' || e.target.id === 'son-volMusique') { optionSon(e.target.id.slice(4), +e.target.value); return; }
  if (e.target.id !== 'pop-prime') return;
  const v = +e.target.value;
  const o = document.getElementById('pop-prime-val');
  if (o) o.textContent = v ? `${v} crédits par naissance` : 'Aucune prime';
  const a = document.getElementById('pop-prime-apercu');
  if (a) a.innerHTML = apercuPrime(S, v);
});

// Part des troupes envoyee par un clic droit (memorisee sur ce navigateur).
$('#wf-ratio')?.addEventListener('input', e => choisirRatio(+e.target.value));
// Boutons 10 / 25 / 50 / 75 / 100 % du curseur de troupes.
$('#wf-troupes')?.addEventListener('click', e => {
  const b = e.target.closest('[data-ratio]');
  if (b) choisirRatio(+b.dataset.ratio);
});

// Joueur invite : un bouton pour se connecter avec VEX en gardant sa partie
// (la nation passe sur le compte VEX, avec l'administration s'il est admin).
function invite() {
  if (corps.dataset.invite !== '1' || document.getElementById('wf-invite')) return;
  const m = document.querySelector('#profile-menu');
  if (m) m.insertAdjacentHTML('afterbegin', `<a id="wf-invite" href="${esc(corps.dataset.vexDirect)}" title="Votre nation passe sur votre compte VEX : vous la retrouvez partout."><img src="static/img/vex.svg" class="pm-icon-svg-7844" alt="">Se connecter avec VEX</a>`);
}

function memoriserHud() {
  try { localStorage.setItem('wf-hud', JSON.stringify({ i: !!S.inspReduit, t: !!S.troupesReduit, m: !!S.menuReduit })); } catch (x) {}
}
function appliquerHud() {
  corps.classList.toggle('wf-menu-reduit', !!S.menuReduit);
  $('#wf-troupes')?.classList.toggle('reduit', !!S.troupesReduit);
}
// Interface minimale par defaut : menu en icones, barre de troupes compacte.
try {
  const brut = localStorage.getItem('wf-hud');
  // Premiere visite : menu deplie (icones ET noms), plus facile a comprendre.
  const h = brut ? JSON.parse(brut) : { i: false, t: true, m: false };
  S.inspReduit = h.i; S.troupesReduit = h.t; S.menuReduit = h.m;
} catch (x) { S.troupesReduit = true; S.menuReduit = false; }
appliquerHud();

document.addEventListener('keydown', e => {
  if (/input|textarea|select/i.test(document.activeElement?.tagName)) {
    if (e.key === 'Escape') document.activeElement.blur();
    return;
  }
  if (e.key === 'Escape') {
    if (radial) fermerRadial();
    else if (!$('#wf-modale').hidden && $('#wf-modale').dataset.fermable === '1') fermerModale();
    else if (S.ordre) annulerOrdre();
    else if (S.selArmee != null) choisirArmee(null);
    else if (S.selCase != null) choisirCase(null);
    else if (S.panneau) ouvrirPanneau('carte');
    return;
  }
  // H : masquer / afficher toute l'interface par-dessus la carte.
  if (e.key.toLowerCase() === 'h' && !e.ctrlKey && !e.altKey) {
    corps.classList.toggle('wf-sans-hud');
    if (corps.classList.contains('wf-sans-hud')) toast('Interface masquée : appuyez sur H pour la réafficher.', 'info');
    return;
  }
  const n = parseInt(e.key, 10);
  if (n >= 1 && n <= MENU.length && !e.ctrlKey && !e.altKey) ouvrirPanneau(MENU[n - 1][0]);
});

// Boutons de mode de carte
document.querySelectorAll('[data-mode-carte]').forEach(b => b.addEventListener('click', () => {
  document.querySelectorAll('[data-mode-carte]').forEach(x => x.classList.toggle('actif', x === b));
  S.carte?.setMode(b.dataset.modeCarte);
  majLegende();
}));

/** Mode religions : legende des couleurs (religions presentes sur la carte). */
function majLegende() {
  const el = $('#wf-legende');
  if (!el) return;
  if (!S.carte || S.carte.mode !== 'religions') { el.hidden = true; return; }
  const n = new Map();
  for (let i = 0; i < S.carte.rel.length; i++) { const r = S.carte.rel[i]; if (r) n.set(r, (n.get(r) || 0) + S.carte.habitants(i)); }
  const total = [...n.values()].reduce((a, b) => a + b, 0) || 1;
  el.innerHTML = `<b>${ico('place-of-worship')} Religions du monde</b>` + S.defs.religions.filter(r => n.has(r.id)).sort((a, b) => n.get(b.id) - n.get(a.id))
    .map(r => `<div><span class="wf-rel-pastille" style="--rc:${r.couleur}"></span>${esc(r.nom)}<small>${Math.round(n.get(r.id) / total * 100)} %</small></div>`).join('')
    + `<div class="wf-legende-rev"><span class="wf-rel-pastille" style="--rc:#ef4444"></span>Province en révolte</div>`;
  el.hidden = false;
}
// Case au centre de la carte (ligne du milieu, colonne du milieu).
const caseCentre = () => Math.floor(S.g.h / 2) * S.g.l + Math.floor(S.g.l / 2);
$('#wf-recentrer').addEventListener('click', () => { if (S.moi) S.carte.centrerSur(S.moi.capitale, 30); else S.carte.centrerSur(caseCentre(), 70); });
$('#wf-vue-globale').addEventListener('click', () => S.carte.centrerSur(caseCentre(), S.carte.dMax * 0.9));

// Horloge + rafraichissement leger (comptes a rebours)
setInterval(() => {
  $('#wf-horloge').textContent = new Date().toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
  if (S.pret) majAlertes();
}, 1000);

// Dev : le menu profil pointe vers la deconnexion locale, et
// devTout() (console du navigateur) donne toutes les technologies et des
// ressources pour tester la fin de partie. Refuse par le serveur hors mode dev.
if (corps.dataset.mode === 'reseau') {
  // Connexion reseau : se deconnecter de WFront (pas du nœud VEX).
  document.querySelectorAll('#profile-menu a').forEach(a => { if (a.href.includes('logout')) a.href = 'deconnexion'; });
}
if (corps.dataset.mode === 'dev') {
  document.querySelectorAll('#profile-menu a').forEach(a => { if (a.href.includes('logout')) a.href = 'dev/sortir'; });
  // Seulement avec la cle d'administration (le serveur le verifie aussi).
  window.devTout = () => S.joueur?.admin ? agir('dev_tout') : console.warn("devTout : clé d'administration requise (page /admin).");
}

initRadial();
connecter();
// Ligne d'aide de la barre de troupes : ecrite dans la page, pour la souris.
{ const a = $('#wf-troupes > small'); if (a) a.textContent = geste(a.textContent); }
