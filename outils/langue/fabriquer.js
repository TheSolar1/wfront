// Fabrique la version anglaise du site a partir de la version francaise :
//   static/js/*.js  -> static/js-en/*.js   (memes modules, textes traduits)
//   static/*.html   -> static/en/*.html
//   textes du serveur (src/*.rs) -> static/js-en/dico.js
// Traductions : outils/langue/en.json (cle = texte francais).
//   node outils/langue/fabriquer.js             fabrique tout
//   node outils/langue/fabriquer.js --verifier  echoue s'il manque une
//                       traduction ou si les fichiers fabriques sont vieux
const fs = require('fs'), path = require('path');
const X = require('./extraire.js');
const RACINE = path.join(__dirname, '..', '..');
const CAT = JSON.parse(fs.readFileSync(path.join(__dirname, 'en.json'), 'utf8'));
const verifier = process.argv.includes('--verifier');
const norme = s => s.replace(/\s*\n\s*/g, ' ');
const client = new Map(Object.entries(CAT.client)), serveur = new Map(Object.entries(CAT.serveur));
const garder = new Set(CAT.inchanges);
const manque = new Set(), vus = new Set();

// Remplacements qui ne sont pas des textes (nombres, dates) ou des mots trop
// ambigus pour etre traduits partout. [fichier, avant, apres]
const RETOUCHES = CAT.retouches;

/** Traduit les unites d'un texte decode ; null si rien ne change. */
function traduire(texte, douteux, ou) {
  let r = '', pos = 0, change = false;
  for (const u of X.unites(texte)) {
    const { cle, ordre } = X.cle(norme(u.texte));
    const t = client.get(cle);
    if (t === undefined) { if (!garder.has(cle) && !douteux(cle)) manque.add(`${ou} : ${cle}`); continue; }
    vus.add(cle);
    r += texte.slice(pos, u.debut) + t.replace(/\{(\d+)\}/g, (m, n) => ordre[n] === undefined ? m : `\uE000${ordre[n]}\uE001`);
    pos = u.fin; change = true;
  }
  return change ? r + texte.slice(pos) : null;
}

function traduireJS(source, ou) {
  const l = X.chaines(source);
  const rendre = (a, b) => {
    let r = '', pos = a;
    for (const c of l) {
      if (c.debut < pos || c.fin > b) continue;
      r += source.slice(pos, c.debut) + litteral(c);
      pos = c.fin;
    }
    return r + source.slice(pos, b);
  };
  const litteral = c => {
    const sur = k => X.identifiant(k) && !(X.affiche(c.n) === true || c.genre === 'gabarit' && /<[a-z]/.test(c.texte));
    // Un mot seul qui peut etre du code n'est traduit qu'en position de texte.
    const t = sur(X.cle(norme(c.texte)).cle) ? null : traduire(c.texte, sur, ou);
    if (t === null) {
      let r = '', pos = c.debut;
      for (const [a, b] of c.exprs) { r += source.slice(pos, a) + rendre(a, b); pos = b; }
      return r + source.slice(pos, c.fin);
    }
    if (c.genre === 'chaine') return "'" + JSON.stringify(t).slice(1, -1).replace(/\\"/g, '"').replace(/'/g, "\\'") + "'";
    return '`' + t.split(/(\uE000\d+\uE001)/).map(m => {
      const e = /^\uE000(\d+)\uE001$/.exec(m);
      return e ? '${' + rendre(...c.exprs[+e[1]]) + '}' : m.replace(/\\/g, '\\\\').replace(/`/g, '\\`').replace(/\$\{/g, '\\${');
    }).join('') + '`';
  };
  return rendre(0, source.length);
}

function traduireHTML(s, ou) {
  return s.split(/(<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>)/).map(m => {
    const js = /^(<script(?: type="module")?>)([\s\S]*)(<\/script>)$/.exec(m);
    if (js) return js[1] + traduireJS(js[2], ou) + js[3];
    if (/^<(script|style)/.test(m)) return m;
    return traduire(m, () => false, ou) ?? m;
  }).join('').replace(/static\/js\//g, 'static/js-en/').replace('<html lang="fr"', '<html lang="en"')
    .replace(/langue\?l=en/g, 'langue?l=fr').replace(/lang="en">English</g, 'lang="fr">Français<');
}

const sortie = {};
const retoucher = (f, s) => {
  for (const [ou, a, b] of RETOUCHES) if (ou === '*' || ou === f) {
    if (ou !== '*' && !s.includes(a)) throw new Error(`Retouche introuvable dans ${f} : ${a}`);
    s = s.split(a).join(b);
  }
  return s;
};
const ENTETE = '// Fichier fabrique par outils/langue/fabriquer.js : ne pas modifier a la main.\n';
for (const f of fs.readdirSync(path.join(RACINE, 'static/js')).filter(f => f.endsWith('.js') && f !== 'dico.js')) {
  const s = fs.readFileSync(path.join(RACINE, 'static/js', f), 'utf8');
  sortie['static/js-en/' + f] = ENTETE + (f === 'langue.js' ? s : retoucher(f, traduireJS(s, f)));
}
for (const f of fs.readdirSync(path.join(RACINE, 'static')).filter(f => f.endsWith('.html'))) {
  sortie['static/en/' + f] = traduireHTML(fs.readFileSync(path.join(RACINE, 'static', f), 'utf8'), f);
}

// Textes du serveur : ceux que le joueur peut lire.
const dico = { ...CAT.scripts };
for (const f of fs.readdirSync(path.join(RACINE, 'src')).filter(f => f.endsWith('.rs') && f !== 'essais.rs')) {
  for (const c of X.chainesRust(fs.readFileSync(path.join(RACINE, 'src', f), 'utf8'))) {
    const k = X.motifRust(c.texte);
    if (!X.texteRust(k, c.avant)) continue;
    const t = serveur.get(k);
    if (t !== undefined) { vus.add('s:' + k); dico[k.replace('{n}', '{0}')] = t; }
    else if (!garder.has(k)) manque.add(`${f} : ${k}`);
  }
}
const trie = Object.fromEntries(Object.entries(dico).sort(([a], [b]) => a < b ? -1 : 1));
sortie['static/js-en/dico.js'] = ENTETE + 'export default ' + JSON.stringify(trie, null, 0).replace(/","/g, '",\n"') + ';\n';

let rate = false;
if (manque.size) { rate = true; console.error(`${manque.size} texte(s) sans traduction :\n` + [...manque].map(k => '  ' + JSON.stringify(k)).join('\n')); }
const inutiles = [...client.keys()].filter(k => !vus.has(k)).concat([...serveur.keys()].filter(k => !vus.has('s:' + k)));
if (inutiles.length) console.error(`${inutiles.length} traduction(s) inutile(s) :\n` + inutiles.map(k => '  ' + JSON.stringify(k)).join('\n'));
if (verifier) {
  for (const [f, s] of Object.entries(sortie)) {
    const p = path.join(RACINE, f);
    if (!fs.existsSync(p) || fs.readFileSync(p, 'utf8') !== s) { rate = true; console.error('A refabriquer : ' + f); }
  }
} else for (const [f, s] of Object.entries(sortie)) {
  fs.mkdirSync(path.dirname(path.join(RACINE, f)), { recursive: true });
  fs.writeFileSync(path.join(RACINE, f), s);
}
console.log(`${Object.keys(sortie).length} fichiers, ${client.size + serveur.size} traductions${rate ? ' : A CORRIGER' : ''}`);
process.exit(rate ? 1 : 0);
