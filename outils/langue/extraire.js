// Textes francais des fichiers du client, par « unites » a traduire.
// Une unite : un texte sans balise de bloc, ou les expressions ${...} sont
// remplacees par {0}, {1}... (que la traduction peut deplacer ou supprimer).
const path = require('path');
const { execSync } = require('child_process');
function charger(nom) {
  try { return require(nom); } catch (e) { return require(path.join(execSync('npm root -g').toString().trim(), nom)); }
}
const ts = charger('typescript');

// Balises gardees DANS une unite (mise en forme du texte).
const INLINE = '(?:b|i|em|strong|br|sup|u|kbd|code)';
const COUPE = new RegExp(`(<!--[\\s\\S]*?-->|</?(?!${INLINE}\\b)[a-zA-Z][^<>]*>)`);
const ATTR = /(\s(?:title|placeholder|aria-label|alt|label|data-info|value)=")([^"]*)(")/g;
const LETTRE = /[A-Za-zÀ-ÿœŒ]{2,}/;
const estCode = s => !s.trim() || !LETTRE.test(s.replace(/\uE000\d+\uE001|<[^>]*>|&\w+;/g, ' ').replace(/https?:\S+/g, ' '));

/** Decoupe un texte (HTML possible) et rend [{texte, debut, fin}]. */
function unites(s) {
  const l = [];
  const ajoute = (t, base) => {
    const g = t.match(/^\s*/)[0].length, d = t.match(/\s*$/)[0].length;
    if (estCode(t)) return;
    l.push({ texte: t.slice(g, t.length - d), debut: base + g, fin: base + t.length - d });
  };
  if (!/<[a-zA-Z!/]/.test(s)) {
    // Morceau de balise (attributs) ou texte simple.
    if (/^\s*[\w-]+="/.test(s) || /="[^"]*$/.test(s)) attributs(s, 0, ajoute); else ajoute(s, 0);
    return l;
  }
  let pos = 0;
  for (const m of s.split(COUPE)) {
    if (COUPE.test(m) && m.startsWith('<')) { if (!m.startsWith('<!--')) attributs(m, pos, ajoute); } else ajoute(m, pos);
    pos += m.length;
  }
  return l;
}
function attributs(m, pos, ajoute) {
  for (const a of m.matchAll(ATTR)) {
    if (a[1].trim() === 'value="' && !/[À-ÿ ]/.test(a[2])) continue;
    ajoute(a[2], pos + a.index + a[1].length);
  }
}

/** Chaines d'un module JS : [{debut, fin, source, code, exprs, unites, ident}]. */
function chaines(texte) {
  const sf = ts.createSourceFile('x.js', texte, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
  const l = [];
  (function visite(n) {
    if (ts.isImportDeclaration(n) || ts.isExportDeclaration(n)) return;
    if (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n)) {
      l.push({ n, debut: n.getStart(), fin: n.getEnd(), texte: n.text, exprs: [], parent: n.parent, genre: ts.isStringLiteral(n) ? 'chaine' : 'gabarit' });
    } else if (ts.isTemplateExpression(n)) {
      let t = n.head.text; const ex = [];
      n.templateSpans.forEach((s, i) => { t += `\uE000${i}\uE001` + s.literal.text; ex.push([s.expression.getStart(), s.expression.getEnd()]); });
      l.push({ n, debut: n.getStart(), fin: n.getEnd(), texte: t, exprs: ex, parent: n.parent, genre: 'gabarit' });
    }
    ts.forEachChild(n, visite);
  })(sf);
  return l;
}
/** Cle de traduction d'une unite : ses expressions renumerotees {0}, {1}... */
function cle(texte) {
  const ordre = [];
  const k = texte.replace(/\uE000(\d+)\uE001/g, (_, n) => { let i = ordre.indexOf(n); if (i < 0) i = ordre.push(n) - 1; return `{${i}}`; });
  return { cle: k, ordre };
}
/** Un litteral est-il affiche comme texte ? (vrai, faux, ou null : on ne sait pas) */
function affiche(n) {
  let e = n, p = n.parent;
  for (;;) {
    if (ts.isTemplateSpan(p)) {
      const t = p.parent; const i = t.templateSpans.indexOf(p);
      const avant = t.head.text + t.templateSpans.slice(0, i).map(s => '\uE000' + s.literal.text).join('');
      const a = avant.lastIndexOf('<'), b = avant.lastIndexOf('>');
      if (a >= 0 || b >= 0) return b > a || (a > b && /(title|placeholder|aria-label)="[^"]*$/.test(avant));
      e = t; p = t.parent; continue;
    }
    if (ts.isConditionalExpression(p)) { if (p.condition === e) return false; e = p; p = p.parent; continue; }
    if (ts.isParenthesizedExpression(p)) { e = p; p = p.parent; continue; }
    if (ts.isBinaryExpression(p)) {
      if (['||', '??', '+', '&&'].includes(p.operatorToken.getText())) { e = p; p = p.parent; continue; }
      return false;
    }
    if (ts.isCallExpression(p) && p.expression.getText() === 'esc') { e = p; p = p.parent; continue; }
    return null;
  }
}
/** Un mot en minuscules, un nom de classe, un chemin... : sans doute du code. */
const identifiant = s => /^[\w\-.:#/\[\]=,*>()'"+ ]*$/.test(s) && !/[A-ZÀ-ÿ][a-zà-ÿ]/.test(s) && !/[A-Za-z]{2,} [A-Za-z]{2,}/.test(s);

/** Unites a traduire d'un module : cles sures, et mots douteux a part. */
function unitesModule(source) {
  const sures = [], mots = [];
  for (const c of chaines(source)) for (const u of unites(c.texte)) {
    const k = cle(u.texte).cle;
    if (!identifiant(k)) sures.push(k);
    else if (affiche(c.n) === true || c.genre === 'gabarit' && /<[a-z]/.test(c.texte)) sures.push(k);
    else mots.push([k, source.slice(Math.max(0, c.debut - 60), c.fin + 25).replace(/\n/g, ' ')]);
  }
  return { sures, mots };
}
module.exports = { ts, unites, chaines, identifiant, cle, affiche, unitesModule };

/** Chaines d'un fichier Rust, sans les commentaires ni les tests. */
function chainesRust(s) {
  const l = [];
  const t = s.search(/#\[cfg\(test\)\]\s*(?:pub\s+)?mod/);
  if (t > 0) s = s.slice(0, t);
  let i = 0;
  while (i < s.length) {
    if (s.startsWith('//', i)) { i = s.indexOf('\n', i); if (i < 0) break; continue; }
    if (s.startsWith('/*', i)) { i = s.indexOf('*/', i) + 2; continue; }
    if (s[i] === "'") { // caractere ou duree de vie
      const m = /^'(\\u\{[^}]*\}|\\.|[^\\'])'/u.exec(s.slice(i, i + 12));
      i += m ? m[0].length : 1; continue;
    }
    const r = /^r(#+)"/.exec(s.slice(i, i + 6));
    if (r && !/\w/.test(s[i - 1] || '')) { const f = s.indexOf('"' + r[1], i + r[0].length); l.push({ debut: i, texte: s.slice(i + r[0].length, f), avant: s.slice(Math.max(0, i - 60), i) }); i = f + 1 + r[1].length; continue; }
    if (s[i] === '"') {
      let j = i + 1;
      while (s[j] !== '"') j += s[j] === '\\' ? 2 : 1;
      const brut = s.slice(i + 1, j).replace(/\\\n\s*/g, '');
      const texte = brut.replace(/\\u\{([0-9a-fA-F]+)\}/g, (_, h) => String.fromCodePoint(parseInt(h, 16))).replace(/\\n/g, '\n').replace(/\\t/g, '\t').replace(/\\(["'\\])/g, '$1');
      l.push({ debut: i, texte, avant: s.slice(Math.max(0, i - 60), i) });
      i = j + 1; continue;
    }
    i++;
  }
  return l;
}
/** Format Rust -> {0}, {1}... dans l'ordre. */
const motifRust = t => { let k = 0; return t.replace(/\{\{|\}\}|\{[^{}]*\}/g, m => m === '{{' || m === '}}' ? m[0] : m === '{n}' ? m : `{${k++}}`); };
Object.assign(module.exports, { chainesRust, motifRust });

/** Une chaine Rust (en motif) est-elle un texte a lire, et non du code ? */
module.exports.texteRust = (t, avant) => !/^(#!\/bin|SELECT |UPDATE |Bearer |--format)|Path=\//.test(t) && !/println!\(\s*$|expect\(\s*$|header\(|json!\(\{?$/.test(avant)
  && !(/^[\w\-.:#/\[\]=,*{}?&;%]*$/.test(t) && !/^[A-ZÀ-Ý][a-zà-ÿ]/.test(t))
  && /[A-Za-zÀ-ÿ]{2}/.test(t.replace(/\{\d+\}/g, ''));
