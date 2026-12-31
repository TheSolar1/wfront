// Chaque texte du serveur, rempli avec des valeurs, doit donner sa traduction.
//   node outils/langue/essai.mjs
import fs from 'fs';
import { pathToFileURL } from 'url';
const cat = JSON.parse(fs.readFileSync(new URL('./en.json', import.meta.url), 'utf8'));
// Copie du module (le depot n'a pas de package.json « module »).
const dossier = fs.mkdtempSync((process.env.TMPDIR || '/tmp') + '/langue-');
for (const f of ['langue', 'dico']) fs.writeFileSync(`${dossier}/${f}.mjs`, fs.readFileSync(new URL(`../../static/js-en/${f}.js`, import.meta.url), 'utf8').replace("'./dico.js'", "'./dico.mjs'"));
const { tr, ajouterNom } = await import(pathToFileURL(`${dossier}/langue.mjs`));
fs.rmSync(dossier, { recursive: true });
ajouterNom('Allemagne', 'Germany'); ajouterNom('Espagne', 'Spain');
let rate = 0, n = 0;
const valeurs = [['Allemagne', 'Germany'], ['1234', '1234'], ['Espagne', 'Spain'], ['12', '12'], ['7', '7']];
for (const decalage of [0, 1]) for (const [fr, en] of Object.entries(cat.serveur)) {
  const k = fr.replace('{n}', '{0}'), colles = [...k.matchAll(/\}\{(\d)\}/g)].map(x => x[1]);
  // Deux valeurs collees : la seconde est un complement, vide ici.
  const rempli = (s, j) => s.replace(/\{(\d)\}/g, (_, i) => colles.includes(i) ? '' : valeurs[(+i + decalage) % 5][j]);
  const eu = tr(rempli(k, 0)), attendu = rempli(en, 1); n++;
  if (eu !== attendu) { rate++; console.log(`${rempli(k, 0)}\n   eu      : ${eu}\n   attendu : ${attendu}`); }
}
// Phrases composees par le serveur.
for (const [fr, en] of [
  ['Vitesse de construction −10 % pendant 12 h', 'Construction speed −10 % for 12 h'],
  ['Recherche +15 % pendant 24 h', 'Research +15 % for 24 h'],
  ['+217 soldats', '+217 soldiers'], ['+8\u202f199 crédits', '+8,199 credits'], ['+12 points de recherche', '+12 research points'],
  ['Un ministre dans la tourmente : « Le défendre ».', 'A minister in trouble: “Defend the minister”.'],
  ['Trafic d\'armes : « Prendre sa part ». Le pari est gagné.', 'Arms trafficking: “Take your cut”. The gamble paid off.'],
  ['Ressources insuffisantes : il manque 12 Minerais, 5 Uranium.', 'Not enough resources: 12 Ore, 5 Uranium missing.'],
  ['Recherche terminée : Sidérurgie niveau 2.', 'Research complete: Steelmaking level 2.'],
  ['Paix signée entre Allemagne et Espagne. Allemagne rend 3 provinces à Espagne.', 'Peace signed between Germany and Spain. Germany returns 3 provinces to Spain.'],
  ['Conseil mondial : Allemagne propose « Sanctions économiques » visant Espagne. Vote ouvert 24 h.', 'World Council: Germany proposes “Economic sanctions” targeting Spain. Voting open for 24 h.'],
]) { n++; if (tr(fr) !== en) { rate++; console.log(`${fr}\n   eu      : ${tr(fr)}\n   attendu : ${en}`); } }
console.log(`${n} essais, ${rate} rates`);
process.exit(rate ? 1 : 0);
