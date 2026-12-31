// Fichier fabrique par outils/langue/fabriquer.js : ne pas modifier a la main.
// ══════════════════════════════════════════════════════════════════
// logistique.js — Routes, voies ferrees, trains et flottes sur la carte
// Le serveur envoie pour chaque pays ses troncons : [rail, case de depart,
// directions 0 a 5]. Tous les troncons visibles sont fusionnes en deux
// rubans (route, rail) qui epousent le relief ; les trains font la navette
// sur les voies proches de la camera.
// ══════════════════════════════════════════════════════════════════

import * as THREE from '../vendor/three.module.min.js';
import { geometrieBatiment, materielBatiments } from './modeles.js';
import { R } from './sol.js';

const MOBILE = matchMedia('(pointer: coarse)').matches || window.innerWidth < 760;
const VUE_ROUTES = 60;           // recul de camera au-dela duquel on ne les dessine plus
const VUE_TRAINS = 26;
const MAX_TRAINS = MOBILE ? 14 : 36;
const WAGONS = 3;
const LARGEUR = 0.1;           // demi-largeur, en fraction de case
const PAS = 4;                   // points par case

export class Logistique {
  constructor(carte) {
    this.c = carte;
    this.reseaux = new Map();    // pays -> { t: [troncon], coupees: Set }
    this.groupe = new THREE.Group();
    this.flottes = new THREE.Group();
    carte.scene.add(this.groupe, this.flottes);
    this.mats = [this.materiel('route'), this.materiel('rail')];
    this.rubans = [null, null];
    this.cases = new Set();      // cases traversees : pas d'arbres dessus
    this.voies = [];             // troncons ferres visibles, pour les trains
    this.trains = null;
    this.sale = false;
    this.vus = new Map();        // blocus -> objet 3D
  }

  /** Texture d'une case de longueur : chaussee ou voie ferree. */
  materiel(genre) {
    const cv = document.createElement('canvas');
    cv.width = 64; cv.height = 64;
    const x = cv.getContext('2d');
    if (genre === 'route') {
      x.fillStyle = '#6f675b'; x.fillRect(0, 0, 64, 64);
      x.fillStyle = '#41454c'; x.fillRect(0, 8, 64, 48);
      x.fillStyle = '#e9e4d2'; x.fillRect(4, 29, 24, 5); x.fillRect(36, 29, 24, 5);
    } else {
      x.fillStyle = '#8c8375'; x.fillRect(0, 0, 64, 64);
      x.fillStyle = '#5a4431'; for (let k = 0; k < 4; k++) x.fillRect(3 + k * 16, 8, 8, 48);
      x.fillStyle = '#d5dade'; x.fillRect(0, 17, 64, 5); x.fillRect(0, 42, 64, 5);
    }
    const t = new THREE.CanvasTexture(cv);
    t.wrapS = THREE.RepeatWrapping;
    t.colorSpace = THREE.SRGBColorSpace;
    t.anisotropy = 4;
    return new THREE.MeshLambertMaterial({ map: t, polygonOffset: true, polygonOffsetFactor: -5, polygonOffsetUnits: -5 });
  }

  /** Reseaux changes, recus du serveur. */
  recevoir(liste) {
    for (const r of liste) {
      if (!r.t.length) this.reseaux.delete(r.pays);
      else this.reseaux.set(r.pays, { t: r.t.map(([rail, i, pas]) => this.troncon(r.pays, !!rail, i, pas)), coupees: new Set(r.c) });
    }
    const avant = this.cases;
    this.cases = new Set();
    for (const r of this.reseaux.values()) for (const t of r.t) for (const i of t.cases) this.cases.add(i);
    for (const i of this.cases) if (!avant.has(i)) this.c.arbresVisibles(i, false);
    for (const i of avant) if (!this.cases.has(i)) this.c.arbresVisibles(i, !this.c.bat[i]);
    this.sale = true;
  }

  troncon(pays, rail, i, pas) {
    const cases = [i];
    for (const d of pas) { i = this.c.g.voisins(i)[+d]; if (i < 0) break; cases.push(i); }
    return { pays, rail, cases };
  }

  /** Ligne lissee d'un troncon : [x, y, z, case] tous les quarts de case. */
  ligne(t) {
    if (t.pts) return t.pts;
    const P = t.cases.map(i => this.c.pos(i)), pts = [];
    const poser = (x, z, i) => pts.push([x, Math.max(0.02, this.c.altitude(x, z)) + 0.02, z, i]);
    const mi = (a, b) => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    poser(P[0][0], P[0][1], t.cases[0]);
    for (let k = 0; k < P.length; k++) {
      const a = k ? mi(P[k - 1], P[k]) : P[0], b = k < P.length - 1 ? mi(P[k], P[k + 1]) : P[k];
      for (let s = 1; s <= PAS; s++) {
        const u = s / PAS, v = 1 - u;
        poser(v * v * a[0] + 2 * u * v * P[k][0] + u * u * b[0], v * v * a[1] + 2 * u * v * P[k][1] + u * u * b[1], t.cases[k]);
      }
    }
    return (t.pts = pts);
  }

  construire() {
    this.sale = false;
    const { vision } = this.c;
    const tampons = [{ p: [], uv: [] }, { p: [], uv: [] }];
    this.voies = [];
    const demi = LARGEUR * R;
    for (const r of this.reseaux.values()) {
      for (const t of r.t) {
        const pts = this.ligne(t), o = tampons[t.rail ? 1 : 0];
        const visible = i => (!vision || vision[i]) && !r.coupees.has(i);
        let long = 0, avant = null;
        for (let k = 0; k < pts.length; k++) {
          const [x, y, z, i] = pts[k];
          const a = pts[Math.max(0, k - 1)], b = pts[Math.min(pts.length - 1, k + 1)];
          const n = Math.hypot(b[0] - a[0], b[2] - a[2]) || 1, nx = -(b[2] - a[2]) / n * demi, nz = (b[0] - a[0]) / n * demi;
          if (k) long += Math.hypot(x - pts[k - 1][0], z - pts[k - 1][2]) / (demi * 4);
          const s = [x + nx, y, z + nz, x - nx, y, z - nz, long];
          if (avant && visible(i)) {
            const q = avant;
            // Face vers le ciel, sinon l'eclairage la croit a l'ombre.
            o.p.push(q[0], q[1], q[2], s[3], s[4], s[5], q[3], q[4], q[5], q[0], q[1], q[2], s[0], s[1], s[2], s[3], s[4], s[5]);
            o.uv.push(q[6], 0, s[6], 1, q[6], 1, q[6], 0, s[6], 0, s[6], 1);
          }
          avant = s;
        }
        if (t.rail && t.cases.length > 3 && t.cases.every(visible)) this.voies.push(this.voie(t, pts));
      }
    }
    tampons.forEach((o, k) => {
      const vieux = this.rubans[k];
      if (vieux) { this.groupe.remove(vieux); vieux.geometry.dispose(); }
      this.rubans[k] = null;
      if (!o.p.length) return;
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.Float32BufferAttribute(o.p, 3));
      g.setAttribute('uv', new THREE.Float32BufferAttribute(o.uv, 2));
      // Eclairage egal partout : la normale du ruban est verticale.
      const n = new Float32Array(o.p.length);
      for (let i = 1; i < n.length; i += 3) n[i] = 1;
      g.setAttribute('normal', new THREE.BufferAttribute(n, 3));
      const m = new THREE.Mesh(g, this.mats[k]);
      m.receiveShadow = true;
      m.renderOrder = 1 + k;
      this.groupe.add(m);
      this.rubans[k] = m;
    });
  }

  voie(t, pts) {
    const cumul = [0];
    for (let k = 1; k < pts.length; k++) cumul.push(cumul[k - 1] + Math.hypot(pts[k][0] - pts[k - 1][0], pts[k][2] - pts[k - 1][2]));
    const milieu = pts[pts.length >> 1];
    return { pts, cumul, long: cumul.at(-1), x: milieu[0], z: milieu[2], phase: (t.cases[0] * 0.618) % 1, couleur: this.c.pays.get(t.pays)?.couleur || '#607d8b' };
  }

  /** Point et direction a la distance s d'une voie. */
  point(v, s) {
    s = Math.max(0, Math.min(v.long, s));
    let a = 0, b = v.cumul.length - 1;
    while (b - a > 1) { const m = (a + b) >> 1; if (v.cumul[m] <= s) a = m; else b = m; }
    const p = v.pts[a], q = v.pts[b], u = (s - v.cumul[a]) / Math.max(1e-6, v.cumul[b] - v.cumul[a]);
    return [p[0] + (q[0] - p[0]) * u, p[1] + (q[1] - p[1]) * u, p[2] + (q[2] - p[2]) * u, q[0] - p[0], q[1] - p[1], q[2] - p[2]];
  }

  creerTrains() {
    const blanc = '#ffffff';
    const lot = (genre, n) => {
      const m = new THREE.InstancedMesh(geometrieBatiment(genre, blanc), materielBatiments, n);
      m.setColorAt(0, new THREE.Color(blanc));
      m.frustumCulled = false;
      m.castShadow = true;
      this.groupe.add(m);
      return m;
    };
    this.trains = { loco: lot('_loco', MAX_TRAINS), wagon: lot('_wagon', MAX_TRAINS * WAGONS) };
  }

  animerTrains(t) {
    const cam = this.c.cam;
    const proche = cam.d < VUE_TRAINS && this.voies.length > 0;
    if (!proche) { if (this.trains) this.trains.loco.visible = this.trains.wagon.visible = false; return; }
    if (!this.trains) this.creerTrains();
    // Les voies les plus proches du centre de la vue, recalculees deux fois par seconde.
    if (t - (this.dernierTri || 0) > 500) {
      this.dernierTri = t;
      const l = this.voies.filter(v => Math.abs(v.x - cam.x) < cam.d * 2 && Math.abs(v.z - cam.z) < cam.d * 2);
      l.sort((a, b) => Math.hypot(a.x - cam.x, a.z - cam.z) - Math.hypot(b.x - cam.x, b.z - cam.z));
      this.actives = l.slice(0, MAX_TRAINS);
    }
    const { loco, wagon } = this.trains, l = this.actives || [];
    const M = this._m ??= new THREE.Matrix4(), q = this._q ??= new THREE.Quaternion(), e = this._e ??= new THREE.Euler(0, 0, 0, 'YZX');
    const p = this._p ??= new THREE.Vector3(), ech = this._s ??= new THREE.Vector3(), coul = this._c ??= new THREE.Color();
    const taille = R * 0.85, pas = 0.33 * taille, vitesse = 0.5 * R;
    const poser = (im, k, v, s, sens) => {
      const [x, y, z, dx, dy, dz] = this.point(v, s);
      e.set(0, Math.atan2(-dz * sens, dx * sens), Math.atan2(dy * sens, Math.hypot(dx, dz)));
      im.setMatrixAt(k, M.compose(p.set(x, y + 0.004, z), q.setFromEuler(e), ech.setScalar(taille)));
      im.setColorAt(k, coul.set(v.couleur));
    };
    l.forEach((v, k) => {
      const train = pas * WAGONS, utile = Math.max(0.001, v.long - train - pas);
      // Navette, avec un arret a chaque gare.
      const tour = 2 * utile / vitesse + 6;
      const s = (t / 1000 + v.phase * tour) % tour, demi = tour / 2;
      const aller = s < demi, u = Math.min(1, Math.max(0, ((aller ? s : s - demi) - 3) / (demi - 3)));
      const f = u * u * (3 - 2 * u), tete = aller ? train + pas / 2 + f * utile : pas / 2 + (1 - f) * utile;
      poser(loco, k, v, tete, aller ? 1 : -1);
      for (let w = 0; w < WAGONS; w++) poser(wagon, k * WAGONS + w, v, tete + (aller ? -1 : 1) * pas * (w + 1), aller ? 1 : -1);
    });
    loco.count = l.length; wagon.count = l.length * WAGONS;
    for (const im of [loco, wagon]) { im.visible = l.length > 0; im.instanceMatrix.needsUpdate = true; im.instanceColor.needsUpdate = true; }
  }

  /** Flottes de blocus : trois navires et une pastille. */
  majFlottes(liste) {
    const vus = new Set();
    for (const b of liste) {
      if (!b.actif) continue;
      const couleur = this.c.pays.get(b.de)?.couleur || '#607d8b';
      const cle = `${b.id}|${b.case}|${couleur}|${b.navires}`;
      vus.add(cle);
      if (this.vus.has(cle)) continue;
      const g = new THREE.Group();
      for (const [x, z, e] of [[0, 0, 1], [-0.75, 0.62, 0.8], [0.6, 0.72, 0.8]].slice(0, Math.min(3, b.navires))) {
        const m = new THREE.Mesh(geometrieBatiment('_navire', couleur), materielBatiments);
        m.scale.setScalar(e * R * 2.1);
        m.position.set(x * R * 1.5, 0.01, z * R * 1.5);
        m.rotation.y = 0.5;
        g.add(m);
      }
      const s = this.c.sprite(this.c.texture(`blocus|${couleur}|${b.navires}`, 160, 96, (ctx, w, h) => {
        this.c.dessinerBadge(ctx, 46, h / 2, 38, couleur, 'anchor');
        ctx.font = '700 44px system-ui, sans-serif'; ctx.textBaseline = 'middle';
        ctx.lineWidth = 8; ctx.strokeStyle = '#ffffff'; ctx.strokeText(b.navires, 92, h / 2 + 2);
        ctx.fillStyle = '#1d232b'; ctx.fillText(b.navires, 92, h / 2 + 2);
      }), 1.5, 1, 0.6);
      s.position.set(0, 1.9 * R + 0.4, 0);
      s.renderOrder = 6;              // par-dessus la mer transparente
      g.add(s);
      const [x, z] = this.c.pos(b.case);
      g.position.set(x, 0, z);
      this.flottes.add(g);
      this.vus.set(cle, g);
    }
    for (const [k, g] of this.vus) if (!vus.has(k)) { this.flottes.remove(g); g.traverse(o => o.isSprite && o.material.dispose()); this.vus.delete(k); }
  }

  image(t) {
    const d = this.c.cam.d;
    this.groupe.visible = d < VUE_ROUTES;
    if (this.sale && this.groupe.visible && t - (this.derniere || 0) > 1500) { this.derniere = t; this.construire(); }
    if (this.groupe.visible) this.animerTrains(t);
    // Tangage leger des navires ; taille lisible de loin.
    const e = Math.max(1, Math.min(6, d / 22));
    let k = 0;
    for (const g of this.vus.values()) { g.scale.setScalar(e); g.position.y = Math.sin(t / 900 + k++) * 0.012; }
  }
}
