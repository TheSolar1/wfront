// Fichier fabrique par outils/langue/fabriquer.js : ne pas modifier a la main.
// ══════════════════════════════════════════════════════════════════
// langue.js — textes envoyes par le serveur, dans la langue de la page
// Le serveur parle francais. En anglais, un dictionnaire (dico.js) les
// traduit ici : phrases entieres, ou modeles avec {0}, {1}...
// ══════════════════════════════════════════════════════════════════
import DICO from './dico.js';

export const LANGUE = DICO ? 'en' : 'fr';

const exact = new Map(), minuscule = new Map(), cache = new Map();
let modeles = [];
if (DICO) for (const [fr, en] of Object.entries(DICO)) {
  const cle = fr.trim(), val = en.trim();
  if (!/\{\d+\}/.test(cle)) {
    exact.set(cle, val);
    minuscule.set(cle.toLowerCase(), val.length > 1 && /^[A-Z][a-z]/.test(val) ? val[0].toLowerCase() + val.slice(1) : val);
    continue;
  }
  const ordre = [], bouts = [''];
  let src = '';
  cle.split(/(\{\d+\})/).forEach(b => {
    if (/^\{\d+\}$/.test(b)) { ordre.push(b.slice(1, -1)); src += '([\\s\\S]*?)'; bouts.push(''); }
    else { src += b.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'); bouts[bouts.length - 1] = b; }
  });
  const lettres = bouts.join('').replace(/[^A-Za-zÀ-ÿœ]/g, '').length;
  if (lettres < 3) continue;
  modeles.push({ re: new RegExp('^' + src + '$'), ordre, en: val, bout: bouts.reduce((a, b) => b.length > a.length ? b : a, ''), poids: bouts.join('').length });
}
modeles.sort((a, b) => b.poids - a.poids);

/** Noms propres traduits (pays) : ajoutes au dictionnaire. */
export function ajouterNom(fr, en) { if (DICO && fr && en && fr !== en) { exact.set(fr, en); cache.clear(); } }

/** Un texte du serveur dans la langue de la page (inchange si inconnu). */
export function tr(s) {
  if (!DICO || typeof s !== 'string' || !s) return s;
  let r = cache.get(s);
  if (r === undefined) {
    const g = s.match(/^\s*/)[0], c = s.trim(), d = c ? s.slice(g.length + c.length) : '';
    r = c ? g + traduire(c).replace(/(\d)[\u202f\u00a0 ](?=\d{3}(?!\d))/g, '$1,') + d : s;
    if (cache.size > 6000) cache.clear();
    cache.set(s, r);
  }
  return r;
}
const LIENS = { ' et ': ' and ', ' : ': ': ', '« ': '“', ' »': '”' };
function traduire(c) {
  const e = exact.get(c);
  if (e !== undefined) return e;
  if (!/[A-Za-zÀ-ÿ]/.test(c)) return /^[−+-]?\d+,\d+( ?%)?$/.test(c) ? c.replace(',', '.') : c;
  for (const m of modeles) {
    if (!c.includes(m.bout)) continue;
    const x = m.re.exec(c);
    if (x) return m.en.replace(/\{(\d+)\}/g, (_, n) => { const k = m.ordre.indexOf(n); return k < 0 ? '' : tr(x[k + 1]); });
  }
  const b = minuscule.get(c);
  if (b !== undefined) return b;
  // Quantite et nom : « 12 Minerais », « 3 × Tomahawk », « Uranium 5 ».
  let q = /^([−+-]?[\d\s.,]+(?:×\s*)?(?:%\s*)?)(\D.*)$/s.exec(c);
  if (q) { const t = tr(q[2]); if (t !== q[2]) return q[1] + t; }
  // Nom puis valeur : « Vitesse de construction −10 ».
  q = /^(\D*[A-Za-zÀ-ÿ])( [−+-][\d.,]+.*)$/s.exec(c);
  if (q) { const t = tr(q[1]); if (t !== q[1]) return t + q[2]; }
  // Plusieurs phrases ou une liste : morceau par morceau.
  for (const sep of [/([.!?»] )/, /( · |, | : | et |« | »)/]) {
    const l = c.split(sep);
    if (l.length < 3) continue;
    for (let k = 2; k < l.length; k += 2) {
      const a = (l.slice(0, k).join('')).trimEnd(), z = l.slice(k).join('');
      const fin = l[k - 1].slice(l[k - 1].trimEnd().length) || '';
      if (sep.source.startsWith('([')) {
        const ta = tr(a), tz = tr(z);
        if (ta !== a || tz !== z) return ta + fin + tz;
      }
    }
    if (!sep.source.startsWith('([')) {
      const t = l.map((x, k) => k % 2 ? (LIENS[x] ?? x) : tr(x));
      if (t.some((x, k) => !(k % 2) && x !== l[k])) return t.join('');
    }
  }
  return c;
}

// Champs qui servent d'identifiants : jamais traduits.
const CODES = new Set(['id', 'icone', 'icon', 'genre', 'branche', 'tech', 'techs', 'categorie', 'classe', 'domaine', 'type', 'couleur', 'batiment', 'sym', 'code', 'produit', 'lanceur', 'lanceurs', 'exige', 'prerequis', 'embleme']);
/** Traduit en place tous les textes connus d'un objet de definitions. */
export function trProfond(o) {
  if (!DICO || !o || typeof o !== 'object') return o;
  for (const k of Object.keys(o)) {
    const v = o[k];
    // Un mot seul en minuscules est un identifiant : traduit s'il est connu tel quel.
    if (typeof v === 'string') { if (!CODES.has(k)) o[k] = exact.get(v) ?? (v.includes(' ') ? tr(v) : v); } else if (v && typeof v === 'object') trProfond(v);
  }
  return o;
}

// Noms courants, la ou Intl en donne un moins usuel.
const USUELS = { CD: 'DR Congo', CG: 'Republic of the Congo', CI: 'Ivory Coast', MM: 'Myanmar', PS: 'Palestine', TR: 'Turkey' };
let regions = null;
/** Nom d'un vrai pays (code a deux lettres) dans la langue de la page. */
export function nomPays(code, nomFr) {
  if (!DICO || !/^[A-Z]{2}$/i.test(code || '')) return tr(nomFr);
  try {
    regions ||= new Intl.DisplayNames(['en'], { type: 'region' });
    return USUELS[code.toUpperCase()] || regions.of(code.toUpperCase()) || nomFr;
  } catch { return nomFr; }
}

/** Change de langue : le serveur lit ce cookie pour choisir la page. */
export function choisirLangue(l) {
  document.cookie = `wf_langue=${l}; Path=/; SameSite=Lax; Max-Age=31536000`;
  location.reload();
}

// ── Telephone et tablette : les gestes de la souris deviennent ceux du doigt ──
/** Ecran tactile sans souris : ni survol, ni clic droit. */
export const TACTILE = typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches;
const GESTES = {
  fr: [
    [/<b>Glissez<\/b> la carte pour vous déplacer, <b>molette<\/b> pour zoomer/g, '<b>Glissez</b> la carte pour vous déplacer, <b>pincez</b> pour zoomer'],
    [/<b>molette<\/b> pour zoomer, <b>clic droit \+ glisser<\/b> pour pivoter/g, '<b>pincez</b> pour zoomer, <b>tournez deux doigts</b> pour pivoter'],
    [/Passez la souris dessus pour/g, 'Touchez une ressource pour'],
    [/Faites un (<b>)?clic droit(<\/b>)? sur/g, '$1Restez appuyé$2 sur'], [/<b>Clic droit sur/g, '<b>Restez appuyé sur'],
    [/Clic droit/g, 'Appui long'], [/clic droit/g, 'appui long'],
    [/Faites un (<b>)?clic gauche(<\/b>)? sur/g, '$1Touchez$2'],
    [/Clic gauche(<\/b>)? sur/g, 'Touchez$1'], [/clic gauche(<\/b>)? sur/g, 'touchez$1'], [/clic gauche dessus/g, 'touchez-la'],
    [/Clic gauche/g, 'Appui court'], [/clic gauche/g, 'appui court'],
    [/Cliquez sur/g, 'Touchez'], [/cliquez sur/g, 'touchez'], [/Cliquez dessus/g, 'Touchez-la'], [/cliquez pour/g, 'touchez pour'], [/\(clic sur/g, '(touchez'],
    [/ \(Échap\)/g, ''],
  ],
  en: [
    [/<b>wheel<\/b> to zoom/g, '<b>pinch</b> to zoom'],
    [/use the <b>wheel<\/b> to zoom/g, '<b>pinch</b> to zoom'], [/<b>right-click \+ drag<\/b>/g, '<b>twist two fingers</b>'],
    [/Hover over it/g, 'Tap a resource'],
    [/Right-click/g, 'Long-press'], [/right-click/g, 'long-press'], [/Left-click/g, 'Tap'], [/left-click/g, 'tap'],
    [/\bClick\b/g, 'Tap'], [/\bclick\b/g, 'tap'], [/ \(Esc\)/g, ''],
  ],
};
/** Texte d'aide avec les gestes de l'appareil (inchange avec une souris). */
export function geste(t) {
  if (!TACTILE || !t) return t;
  for (const [de, a] of GESTES[LANGUE]) t = t.replace(de, a);
  return t;
}
