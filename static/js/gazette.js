// ══════════════════════════════════════════════════════════════════
// gazette.js — Le Front (journal quotidien) et fiches publiques des
// joueurs. Les fiches servent aussi a la page /pays/12, sans compte.
// ══════════════════════════════════════════════════════════════════
import { ico, esc, fmt, fmtPop, contraste, BASE } from './util.js';
import { tr, nomPays } from './langue.js';
import { courbes, tableau } from './graphes.js';

const RUBRIQUES = {
  nucleaire: ['radiation', 'Nucléaire'], guerre: ['burst', 'Guerre'], paix: ['dove', 'Paix'], scandale: ['bullhorn', 'Scandale'], projet: ['landmark-dome', 'Grands projets'],
  diplomatie: ['handshake', 'Diplomatie'], science: ['satellite', 'Science'], territoire: ['map-location-dot', 'Territoire'], record: ['trophy', 'Record'], calme: ['mug-hot', 'Ambiance'],
};
const jour = t => new Date(t * 1000).toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
const jourCourt = t => new Date(t * 1000).toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' });

/** Texte du journal, sans ponctuation seule en debut de ligne. */
const phrase = t => tr(t).replace(/ ([!?:;»%])/g, '\u00a0$1').replace(/« /g, '«\u00a0');

function article(a, une) {
  const [ic, nom] = RUBRIQUES[a.genre] || RUBRIQUES.calme;
  const [chapeau, ...suite] = a.texte.map(phrase);
  return `<article class="${une ? 'une' : ''}">
    ${une ? `<div class="wf-gz-image ${a.genre}">${ico(ic)}</div>` : ''}
    <small class="wf-gz-rubrique">${une ? '' : ico(ic)}${nom}</small>
    <h3>${esc(phrase(a.titre))}</h3>
    <p class="wf-gz-chapeau">${esc(chapeau)}</p>
    ${suite.map(t => `<p>${esc(t)}</p>`).join('')}
    ${a.case != null ? `<button class="wf-lien" data-act="voir" data-case="${a.case}">${ico('location-crosshairs')} Voir sur la carte</button>` : ''}
  </article>`;
}

/** Panneau « Journal du monde ». */
export function panneauGazette(S) {
  const G = S.gazette;
  if (!G) return `<p class="wf-aide">Livraison du journal…</p>`;
  const l = G.editions;
  if (!l.length) return `<p class="wf-aide">${ico('newspaper')} Le premier numéro est sous presse.</p>`;
  const k = Math.max(0, Math.min(l.length - 1, S.gazettePage || 0)), e = l[k];
  const [une, ...autres] = e.articles;
  return `<div class="wf-gazette">
    <header><div><span>N° ${e.numero}</span><span>${esc(jour(e.t))}</span><span>Gratuit</span></div>
      <h2>Le Front</h2><p>Le journal du monde, écrit d'après ce que les joueurs ont vraiment fait</p></header>
    <div class="wf-gz-chiffres">${e.chiffres.map(([n, v]) => `<div><b>${fmt(v)}</b><span>${esc(tr(n))}</span></div>`).join('')}</div>
    ${article(une, true)}
    ${autres.length ? `<div class="wf-gz-colonnes">${autres.map(a => article(a)).join('')}</div>` : ''}
    ${e.breves.length ? `<section class="wf-gz-breves"><h3>En bref</h3><ul>${e.breves.map(b => `<li>${esc(phrase(b))}</li>`).join('')}</ul></section>` : ''}
    <footer><button class="wf-btn petit secondaire" data-act="gazette_page" data-k="${k + 1}" ${k + 1 < l.length ? '' : 'disabled'}>${ico('chevron-left')} Numéro précédent</button>
      <button class="wf-btn petit secondaire" data-act="gazette_page" data-k="${k - 1}" ${k > 0 ? '' : 'disabled'}>Numéro suivant ${ico('chevron-right')}</button></footer>
    <p class="wf-aide">Prochain numéro : ${new Date(G.prochaine * 1000).toLocaleString('fr-FR', { weekday: 'long', hour: '2-digit', minute: '2-digit' })}. <button class="wf-lien" data-act="ouvrir" data-panneau="journal">Voir plutôt les messages de votre pays</button></p>
  </div>`;
}

/** Charge une fiche publique ; null si le pays n'existe pas. */
export async function chargerFiche(id) {
  try {
    const r = await fetch(`${BASE}api/pays/${+id}`, { cache: 'no-store' });
    if (!r.ok) return null;
    const f = await r.json();
    f.nom = f.code ? nomPays(f.code, f.nom) : tr(f.nom);
    return f;
  } catch { return null; }
}

const ISSUES = { victoire: ['Gagnée', 'accent'], defaite: ['Perdue', 'rouge'], nulle: ['Match nul', ''], en_cours: ['En cours', 'orange'] };

/** Contenu d'une fiche. `moi` : ma propre fiche, pour comparer les courbes. */
export function rendreFiche(f, moi = null) {
  const compare = moi && moi.id !== f.id;
  const serie = (d, k, coul) => ({ nom: d.nom, couleur: coul, valeurs: d.histo.map(x => [x[0], x[k]]) });
  const maint = Date.now() / 1000;
  // La valeur du moment termine la courbe (un point toutes les 2 h sinon).
  const vif = d => ({ ...d, histo: d.elimine ? d.histo : [...d.histo, [maint, d.pop, d.score, d.cases]] });
  const a = vif(f), b = compare ? vif(moi) : null;
  const graphe = (titre, k) => {
    const c = courbes([serie(a, k, 'var(--serie-1)'), ...(b ? [serie(b, k, 'var(--serie-2)')] : [])]);
    return c ? `<h4 class="wf-graph-titre">${titre}</h4>${c}` : '';
  };
  const graphes = graphe('Puissance', 2) + graphe('Provinces', 3) + graphe('Habitants', 1);
  const s = f.stats;
  const gagnees = f.guerres.filter(g => g.issue === 'victoire').length;
  return `<div class="wf-fiche">
    <div class="wf-fiche-tete" style="--pc:${esc(f.couleur)}"><span class="wf-drapeau" style="--pc:${esc(f.couleur)};--t:54px;color:${contraste(f.couleur)}">${ico(f.embleme || 'star')}</span>
      <div><h2>${esc(f.nom)}</h2><p>Dirigé par <b>${esc(f.joueur)}</b> depuis le ${jourCourt(f.cree)}${f.bloc ? ` · <span class="wf-bloc-sigle petit" style="--bc:${esc(f.bloc.couleur)}">${esc(f.bloc.sigle)}</span>` : ''}</p>
        ${f.devise ? `<p class="wf-fiche-devise">« ${esc(f.devise)} »</p>` : ''}</div></div>
    ${f.elimine ? `<p class="wf-avert">${ico('skull')} Cette nation a été rayée de la carte.</p>` : ''}
    <div class="wf-stats">
      <div class="wf-stat">${ico('ranking-star')}<b>${f.elimine ? '—' : f.rang + ' / ' + f.nations}</b><span>Rang mondial</span></div>
      <div class="wf-stat">${ico('map-location-dot')}<b>${fmt(f.cases)}</b><span>Provinces</span></div>
      <div class="wf-stat">${ico('people-group')}<b>${fmtPop(f.pop / 1000).split(' ').slice(0, 2).join(' ')}</b><span>Habitants</span></div>
      <div class="wf-stat">${ico('burst')}<b>${gagnees} / ${f.guerres.length}</b><span>Guerres gagnées</span></div>
    </div>
    <h3 class="wf-fiche-titre">${ico('medal')} Médailles <small>${f.medailles.length}</small></h3>
    ${f.medailles.length ? `<div class="wf-fiche-med">${f.medailles.map(m => `<div>${ico(m.icone)}<div><b>${esc(tr(m.nom))}</b><small>${esc(tr(m.desc))}</small></div></div>`).join('')}</div>` : '<p class="wf-aide">Aucune médaille pour l\'instant.</p>'}
    ${f.podiums.length ? `<div class="wf-puces">${f.podiums.map(([t, k]) => `<span class="wf-puce accent">${ico('trophy')}${k === 1 ? 'Premier' : k === 2 ? 'Deuxième' : 'Troisième'} · semaine du ${jourCourt(t)}</span>`).join('')}</div>` : ''}
    <h3 class="wf-fiche-titre">${ico('chart-line')} Évolution</h3>
    ${graphes}
    ${f.histo.length < 2 ? '<p class="wf-aide">Les courbes se remplissent avec le temps (un point toutes les 2 heures).</p>' : tableau([['Puissance', 2], ['Provinces', 3], ['Habitants', 1]].map(([nom, k]) => ({ nom, valeurs: a.histo.map(x => [x[0], x[k]]) })))}
    <h3 class="wf-fiche-titre">${ico('burst')} Guerres <small>${f.guerres.length}</small></h3>
    ${f.guerres.length ? `<div class="wf-liste">${f.guerres.map(g => {
      const [t, c] = ISSUES[g.issue];
      return `<div class="wf-ligne"><div class="wf-ligne-corps"><div class="wf-ligne-titre">Contre ${esc(tr(g.nom))}</div>
        <div class="wf-ligne-sous">${jourCourt(g.debut)}${g.fin ? ' – ' + jourCourt(g.fin) : ''} · ${g.prises} provinces prises, ${g.perdues} perdues</div></div><span class="wf-puce ${c}">${t}</span></div>`;
    }).join('')}</div>` : '<p class="wf-aide">Aucune guerre : un pays pacifique.</p>'}
    <h3 class="wf-fiche-titre">${ico('person-military-rifle')} Carrière militaire</h3>
    <div class="wf-stats petit">
      <div class="wf-stat"><b>${fmt(s.combats_gagnes)}</b><span>Combats gagnés</span></div>
      <div class="wf-stat"><b>${fmt(s.combats_perdus)}</b><span>Combats perdus</span></div>
      <div class="wf-stat"><b>${fmt(s.cases_conquises)}</b><span>Provinces conquises</span></div>
      <div class="wf-stat"><b>${fmt(s.unites_detruites)}</b><span>Puissance ennemie détruite</span></div>
    </div>
  </div>`;
}

export const lienFiche = id => `${location.origin}${BASE}pays/${id}`;

/** Panneau « fiche publique » dans le jeu. */
export function panneauFiche(S) {
  const F = S.fiche;
  if (!F) return '';
  if (F.erreur) return `<p class="wf-avert">${ico('triangle-exclamation')} Fiche introuvable.</p>`;
  if (!F.d) return '<p class="wf-aide">Chargement…</p>';
  return `${rendreFiche(F.d, F.moi)}
    <div class="wf-boutons"><button class="wf-btn petit secondaire" data-act="copier" data-texte="${esc(lienFiche(F.id))}">${ico('link')} Copier le lien public</button>
      ${F.d.elimine ? '' : `<button class="wf-btn petit secondaire" data-act="voir" data-case="${S.pays.get(F.id)?.capitale ?? ''}">${ico('location-crosshairs')} Voir sur la carte</button>`}</div>
    <p class="wf-aide">Cette page est publique : tout le monde peut l'ouvrir avec le lien, même sans compte. Elle ne montre ni vos caisses ni votre armée.</p>`;
}

/** Bloc « Inviter un ami » (panneau Mon pays). */
export function blocInvitation(S) {
  const v = S.moi?.invitations;
  if (!v?.code) return '';
  const lien = `${location.origin}${BASE}?ami=${v.code}`;
  const faits = v.amis.filter(a => a.prime).length;
  return `<div class="wf-section-titre">${ico('user-plus')}<span>Inviter un ami</span><span class="wf-espace"></span><small>${v.amis.length}</small></div>
  <p class="wf-aide">Envoyez ce lien : votre ami pourra prendre un pays près du vôtre. Il reçoit <b>${fmt(v.bonus[0])}</b> crédits, <b>${fmt(v.bonus[1])}</b> minerais et <b>${v.bonus[2]}</b> d'influence en arrivant. Vous recevez la même chose quand il a joué un jour et construit cinq bâtiments (${faits} / ${v.max} amis récompensés).</p>
  <div class="wf-form ligne"><input readonly value="${esc(lien)}" aria-label="Lien d'invitation"><button class="wf-btn" data-act="partager" data-texte="${esc(lien)}">${ico('share-nodes')} Partager</button></div>
  ${v.amis.length ? `<div class="wf-puces">${v.amis.map(a => `<span class="wf-puce ${a.prime ? 'accent' : ''}">${ico(a.prime ? 'circle-check' : 'clock')}${esc(tr(a.nom))}</span>`).join('')}</div>` : ''}`;
}
