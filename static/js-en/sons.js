// Fichier fabrique par outils/langue/fabriquer.js : ne pas modifier a la main.
// ══════════════════════════════════════════════════════════════════
// sons.js — Bruitages et musique calme, fabriques par le navigateur
// (WebAudio) : aucun fichier a telecharger. Tout se regle ou se coupe
// dans les Parametres.
// ══════════════════════════════════════════════════════════════════
export const DEFAUT = { tout: true, combat: true, alertes: true, construction: true, musique: true, volume: 60, volMusique: 35 };

let ctx = null, sortie, effets, musique, echo, bruit;
let R = { ...DEFAUT };
let guerre = false, minuterie = null, prochain = 0, pas = 0;

/** Reglages (S.params.sons) : appliques tout de suite. */
export function reglerSons(r) {
  R = { ...DEFAUT, ...r };
  if (!ctx) return;
  const t = ctx.currentTime;
  effets.gain.setTargetAtTime(R.tout ? (R.volume / 100) ** 1.5 : 0, t, 0.05);
  musique.gain.setTargetAtTime(R.tout && R.musique && !document.hidden ? (R.volMusique / 100) ** 1.5 * 0.7 : 0, t, 0.6);
  if (R.tout && R.musique && !document.hidden) demarrer(); else arreter();
}
/** En guerre, la musique devient plus sombre. */
export function ambiance(enGuerre) { guerre = enGuerre; }

function ouvrir() {
  if (ctx) { if (ctx.state === 'suspended') ctx.resume(); return; }
  const AC = window.AudioContext || window.webkitAudioContext;
  if (!AC) return;
  ctx = new AC();
  sortie = ctx.createDynamicsCompressor();
  sortie.connect(ctx.destination);
  effets = ctx.createGain(); musique = ctx.createGain();
  effets.gain.value = musique.gain.value = 0;
  effets.connect(sortie); musique.connect(sortie);
  // Bruit blanc (explosions) et salle (echo de la musique).
  bruit = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
  const b = bruit.getChannelData(0);
  for (let i = 0; i < b.length; i++) b[i] = Math.random() * 2 - 1;
  const n = ctx.sampleRate * 3, rep = ctx.createBuffer(2, n, ctx.sampleRate);
  for (let c = 0; c < 2; c++) { const d = rep.getChannelData(c); for (let i = 0; i < n; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / n) ** 3; }
  echo = ctx.createConvolver(); echo.buffer = rep;
  const retour = ctx.createGain(); retour.gain.value = 0.35;
  echo.connect(retour).connect(musique);
  reglerSons(R);
}
if (typeof document !== 'undefined') {
  // Les navigateurs n'autorisent le son qu'apres un geste du joueur.
  for (const e of ['pointerdown', 'keydown']) document.addEventListener(e, ouvrir, { passive: true });
  document.addEventListener('visibilitychange', () => reglerSons(R));
}

// ── Briques ───────────────────────────────────────────────────────
function note(f, t, duree, vol, { type = 'sine', vers = null, attaque = 0.01, dest = effets, filtre = 0 } = {}) {
  const o = ctx.createOscillator(), g = ctx.createGain();
  o.type = type; o.frequency.setValueAtTime(f, t);
  if (vers) o.frequency.exponentialRampToValueAtTime(vers, t + duree);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(vol, t + attaque);
  g.gain.exponentialRampToValueAtTime(0.0001, t + duree);
  let s = o;
  if (filtre) { const q = ctx.createBiquadFilter(); q.type = 'lowpass'; q.frequency.value = filtre; o.connect(q); s = q; }
  s.connect(g).connect(dest);
  o.start(t); o.stop(t + duree + 0.05);
  return g;
}
function souffle(t, duree, vol, de, a, type = 'lowpass') {
  const s = ctx.createBufferSource(), q = ctx.createBiquadFilter(), g = ctx.createGain();
  s.buffer = bruit; s.loop = true;
  q.type = type; q.frequency.setValueAtTime(de, t); q.frequency.exponentialRampToValueAtTime(a, t + duree);
  g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(0.0001, t + duree);
  s.connect(q).connect(g).connect(effets);
  s.start(t, Math.random()); s.stop(t + duree + 0.05);
}

// ── Bruitages ─────────────────────────────────────────────────────
const SONS = {
  combat: (t, v) => { for (let k = 0; k < 5; k++) souffle(t + k * 0.09 + Math.random() * 0.03, 0.07, 0.35 * v, 2600, 700, 'bandpass'); },
  explosion: (t, v) => { souffle(t, 1.1, 0.8 * v, 1400, 60); note(95, t, 0.7, 0.7 * v, { vers: 32 }); },
  tir: (t, v) => { souffle(t, 0.9, 0.35 * v, 500, 3200, 'bandpass'); },
  interception: (t, v) => { souffle(t, 0.5, 0.4 * v, 4200, 500); note(900, t, 0.25, 0.12 * v, { vers: 300, type: 'triangle' }); },
  nucleaire: (t, v) => { souffle(t, 5, v, 900, 35); note(60, t, 4.5, 0.9 * v, { vers: 22 }); souffle(t + 0.6, 3.5, 0.5 * v, 240, 60); },
  alerte: t => { for (let k = 0; k < 3; k++) { note(620, t + k * 0.42, 0.2, 0.22, { type: 'triangle' }); note(465, t + k * 0.42 + 0.2, 0.2, 0.22, { type: 'triangle' }); } },
  construction: t => { for (const d of [0, 0.17, 0.34]) { note(1150, t + d, 0.09, 0.14, { type: 'triangle', vers: 700 }); souffle(t + d, 0.04, 0.16, 3500, 1500, 'bandpass'); } note(784, t + 0.55, 0.6, 0.12); note(1047, t + 0.62, 0.8, 0.1); },
  recherche: t => [659, 784, 988, 1319].forEach((f, k) => note(f, t + k * 0.09, 0.7, 0.09)),
  victoire: t => [[392, 0], [523, 0.16], [659, 0.32], [784, 0.48]].forEach(([f, d]) => { note(f, t + d, d === 0.48 ? 1 : 0.3, 0.12, { type: 'triangle' }); note(f / 2, t + d, 0.4, 0.07, { type: 'sawtooth', filtre: 900 }); }),
  journal: t => { souffle(t, 0.25, 0.1, 5000, 2500, 'highpass'); note(880, t + 0.1, 0.5, 0.07); },
};
const GENRE = { combat: 'combat', explosion: 'combat', tir: 'combat', interception: 'combat', nucleaire: 'combat', alerte: 'alertes', journal: 'alertes', victoire: 'alertes', construction: 'construction', recherche: 'construction' };
const dernier = {};

/** Joue un bruitage (force : 0 a 1, selon la distance). */
export function son(nom, force = 1) {
  if (!ctx || ctx.state !== 'running' || !R.tout || !R[GENRE[nom]] || force < 0.04) return;
  const t = ctx.currentTime;
  // Le meme bruit ne se repete pas en rafale.
  if (t - (dernier[nom] ?? -9) < (nom === 'combat' ? 0.5 : nom === 'explosion' ? 0.12 : 0.8)) return;
  dernier[nom] = t;
  SONS[nom](t + 0.01, force);
}

/** Bruit d'un effet de la carte. */
const EFFETS = {
  bataille: 'combat', combat: 'combat', obus: 'explosion', explosion: 'explosion', balistique: 'explosion', hypersonique: 'explosion', bombardement: 'explosion', frappe: 'explosion',
  interception: 'interception', fusee: 'tir', nucleaire: 'nucleaire', missile_nucleaire: 'nucleaire', antimatiere: 'nucleaire', trou_noir: 'nucleaire',
};
export function sonEffet(genre, force) { const n = EFFETS[genre] || (force > 0.1 ? 'explosion' : null); if (n) son(n, n === 'nucleaire' ? Math.max(0.35, force) : force); }

// ── Musique : nappes lentes et quelques notes, sans boucle audible ──
const PAIX = [[57, 60, 64, 71], [53, 57, 60, 67], [60, 64, 67, 74], [55, 59, 62, 69], [57, 60, 67, 72], [50, 57, 60, 65]];
const GUERRE = [[45, 52, 57, 60], [41, 48, 53, 56], [43, 50, 55, 58], [40, 47, 52, 59]];
const hz = n => 440 * 2 ** ((n - 69) / 12);
function demarrer() { if (!minuterie) { prochain = Math.max(prochain, ctx.currentTime + 0.3); minuterie = setInterval(composer, 700); } }
function arreter() { clearInterval(minuterie); minuterie = null; }
function composer() {
  if (!ctx || ctx.state !== 'running') return;
  if (prochain < ctx.currentTime) prochain = ctx.currentTime + 0.2;
  while (prochain < ctx.currentTime + 2) {
    const suite = guerre ? GUERRE : PAIX, accord = suite[(pas + (Math.random() < 0.2 ? 1 : 0)) % suite.length], L = guerre ? 7 : 9;
    for (const [k, n] of accord.entries()) for (const d of [-4, 4]) {
      const o = ctx.createOscillator(), g = ctx.createGain(), q = ctx.createBiquadFilter();
      o.type = guerre ? 'sawtooth' : 'triangle'; o.frequency.value = hz(n); o.detune.value = d;
      q.type = 'lowpass'; q.frequency.setValueAtTime(guerre ? 260 : 420, prochain); q.frequency.linearRampToValueAtTime(guerre ? 420 : 900, prochain + L / 2); q.frequency.linearRampToValueAtTime(300, prochain + L + 3);
      g.gain.setValueAtTime(0, prochain); g.gain.linearRampToValueAtTime(0.055 - k * 0.006, prochain + 3); g.gain.setValueAtTime(0.055 - k * 0.006, prochain + L - 1); g.gain.linearRampToValueAtTime(0, prochain + L + 3);
      o.connect(q).connect(g); g.connect(musique); g.connect(echo);
      o.start(prochain); o.stop(prochain + L + 3.1);
    }
    // Quelques notes isolees, prises dans l'accord.
    for (let k = 0; k < (guerre ? 2 : 4); k++) if (Math.random() < 0.7) {
      const g = note(hz(accord[Math.floor(Math.random() * accord.length)] + (guerre ? 12 : 24)), prochain + 1 + Math.random() * (L - 1), 2.6, 0.05, { dest: musique });
      g.connect(echo);
    }
    if (guerre) for (const d of [0, 0.35, 3.5, 3.85]) note(62, prochain + d, 0.9, 0.22, { vers: 38, dest: musique });
    prochain += L; pas++;
  }
}
/** Pour les essais : etat du son. */
export const etatSons = () => ({ ouvert: !!ctx, etat: ctx?.state, musique: !!minuterie, reglages: R, derniers: { ...dernier } });
