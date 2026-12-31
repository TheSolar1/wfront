// Fichier fabrique par outils/langue/fabriquer.js : ne pas modifier a la main.
// ══════════════════════════════════════════════════════════════════
// graphes.js — Courbes (SVG) avec lecture des valeurs au survol
// Le curseur et la bulle vivent hors du SVG : un panneau redessine
// chaque seconde ne les efface pas.
// ══════════════════════════════════════════════════════════════════
import { esc, fmt } from './util.js';

const DIM = { L: 400, H: 150, g: 46, d: 8, h: 10, b: 22 };

/** Echelle verticale : des graduations rondes. */
function graduations(v0, v1) {
  const brut = (v1 - v0) / 3, p = 10 ** Math.floor(Math.log10(brut)), pas = [1, 2, 2.5, 5, 10].map(k => k * p).find(k => k >= brut);
  const l = [];
  for (let v = Math.ceil(v0 / pas) * pas; v <= v1 + pas * 1e-6; v += pas) l.push(Math.abs(v) < pas * 1e-6 ? 0 : v);
  return l;
}

/** Courbes : series = [{ nom, couleur, valeurs: [[t (s), v]...] }]. */
export function courbes(series, unite = '') {
  series = series.map(x => ({ ...x, valeurs: x.valeurs.filter(p => p[1] != null && isFinite(p[1])) })).filter(x => x.valeurs.length);
  const pts = series.flatMap(x => x.valeurs);
  if (pts.length < 2) return '';
  const { L, H, g, d, h, b } = DIM;
  const t0 = Math.min(...pts.map(p => p[0])), t1 = Math.max(...pts.map(p => p[0]));
  let v0 = Math.min(...pts.map(p => p[1])), v1 = Math.max(...pts.map(p => p[1]));
  if (v1 - v0 < Math.max(1, Math.abs(v1) * 0.02)) { const c = (v0 + v1) / 2, e = Math.max(1, Math.abs(c) * 0.02); v0 = c - e; v1 = c + e; }
  const X = t => g + (t - t0) / Math.max(1, t1 - t0) * (L - g - d);
  const Y = v => H - b - (v - v0) / (v1 - v0) * (H - b - h);
  const dec = v => Math.abs(v) < 10 && v % 1 ? 1 : 0;
  const grille = graduations(v0, v1).map(v => `<line x1="${g}" x2="${L - d}" y1="${Y(v).toFixed(1)}" y2="${Y(v).toFixed(1)}" class="wf-graph-grille"/>
    <text x="${g - 6}" y="${(Y(v) + 3).toFixed(1)}" text-anchor="end">${fmt(v, dec(v))}${unite}</text>`).join('');
  const lignes = series.map(x => {
    const f = x.valeurs[x.valeurs.length - 1];
    return `${x.valeurs.length > 1 ? `<polyline points="${x.valeurs.map(p => `${X(p[0]).toFixed(1)},${Y(p[1]).toFixed(1)}`).join(' ')}" fill="none" stroke="${x.couleur}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>` : ''}
      <circle cx="${X(f[0]).toFixed(1)}" cy="${Y(f[1]).toFixed(1)}" r="4" fill="${x.couleur}" class="wf-graph-bout"/>`;
  }).join('');
  const donnees = { t0, t1, unite, s: series.map(x => [x.nom, x.couleur, x.valeurs.map(p => [Math.round(p[0]), +(+p[1]).toFixed(2)])]) };
  return `<svg class="wf-graph" viewBox="0 0 ${L} ${H}" role="img" tabindex="0" aria-label="${esc(series.map(x => x.nom).join(', '))}" data-courbes="${esc(JSON.stringify(donnees))}">${grille}${lignes}
    <text x="${g}" y="${H - 6}">${date(t0)}</text><text x="${L - d}" y="${H - 6}" text-anchor="end">${date(t1)}</text></svg>
    ${series.length > 1 ? `<div class="wf-graph-legende">${series.map(x => `<span><i style="background:${x.couleur}"></i>${esc(x.nom)}</span>`).join('')}</div>` : ''}`;
}

function date(t) { return new Date(t * 1000).toLocaleString('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }); }

/** Les memes chiffres en tableau : un point par jour, le plus recent d'abord. */
export function tableau(colonnes, unJour = 86400) {
  const jours = new Map();
  colonnes.forEach((c, k) => c.valeurs.forEach(([t, v]) => {
    if (v == null) return;
    const j = Math.floor(t / unJour);
    if (!jours.has(j)) jours.set(j, { t, v: [] });
    jours.get(j).v[k] = v;
  }));
  const l = [...jours.entries()].sort((a, b) => b[0] - a[0]).map(x => x[1]);
  if (!l.length) return '';
  return `<details class="wf-graph-table"><summary>Show the numbers</summary><table class="wf-table"><thead><tr><th>Day</th>${colonnes.map(c => `<th class="num">${esc(c.nom)}</th>`).join('')}</tr></thead>
    <tbody>${l.map(x => `<tr><td>${new Date(x.t * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })}</td>${colonnes.map((c, k) => `<td class="num">${x.v[k] == null ? '—' : fmt(x.v[k])}</td>`).join('')}</tr>`).join('')}</tbody></table></details>`;
}

// ── Lecture au survol (souris, doigt, clavier) ────────────────────
let bulle, trait;
function cacher() { if (bulle) { bulle.hidden = trait.hidden = true; } }

function montrer(svg, px) {
  let D;
  try { D = JSON.parse(svg.dataset.courbes); } catch { return; }
  if (!bulle) {
    bulle = Object.assign(document.createElement('div'), { className: 'wf-graph-bulle' });
    trait = Object.assign(document.createElement('div'), { className: 'wf-graph-trait' });
    document.body.append(trait, bulle);
  }
  const r = svg.getBoundingClientRect(), e = r.width / DIM.L, x0 = r.left + DIM.g * e, x1 = r.right - DIM.d * e;
  const t = D.t0 + Math.max(0, Math.min(1, (px - x0) / (x1 - x0))) * (D.t1 - D.t0);
  let vise = null;
  for (const [, , v] of D.s) for (const p of v) if (vise == null || Math.abs(p[0] - t) < Math.abs(vise - t)) vise = p[0];
  bulle.textContent = '';
  bulle.append(Object.assign(document.createElement('small'), { textContent: date(vise) }));
  for (const [nom, couleur, v] of D.s) {
    // Un pays fonde plus tard n'a pas de valeur a cette date.
    if (vise < v[0][0] - 3600 || vise > v[v.length - 1][0] + 7200) continue;
    const p = v.reduce((a, q) => Math.abs(q[0] - vise) < Math.abs(a[0] - vise) ? q : a);
    const l = document.createElement('div'), cle = document.createElement('i');
    cle.style.background = couleur;
    l.append(cle, Object.assign(document.createElement('b'), { textContent: fmt(p[1], Math.abs(p[1]) < 10 && p[1] % 1 ? 1 : 0) + D.unite }), Object.assign(document.createElement('span'), { textContent: nom }));
    bulle.append(l);
  }
  bulle.hidden = trait.hidden = false;
  const X = x0 + (vise - D.t0) / Math.max(1, D.t1 - D.t0) * (x1 - x0);
  trait.style.cssText = `left:${X}px;top:${r.top + DIM.h * e}px;height:${(DIM.H - DIM.h - DIM.b) * e}px`;
  const w = bulle.offsetWidth, h = bulle.offsetHeight;
  bulle.style.left = Math.max(6, Math.min(innerWidth - w - 6, X + 12 + w > innerWidth ? X - w - 12 : X + 12)) + 'px';
  bulle.style.top = Math.max(6, r.top + DIM.h * e - h / 3) + 'px';
}

if (typeof document !== 'undefined') {
  const graphe = e => e.target.closest?.('svg[data-courbes]');
  document.addEventListener('pointermove', e => { const s = graphe(e); if (s) montrer(s, e.clientX); else if (bulle && !bulle.hidden) cacher(); });
  document.addEventListener('pointerdown', e => { const s = graphe(e); if (s) montrer(s, e.clientX); else cacher(); });
  document.addEventListener('scroll', cacher, true);
  document.addEventListener('focusout', e => { if (graphe(e)) cacher(); });
  document.addEventListener('keydown', e => {
    const s = graphe(e);
    if (!s || !/^Arrow(Left|Right)$/.test(e.key)) return;
    e.preventDefault();
    const r = s.getBoundingClientRect(), x = trait && !trait.hidden ? parseFloat(trait.style.left) : r.right;
    montrer(s, x + (e.key === 'ArrowLeft' ? -1 : 1) * r.width / 40);
  });
}
