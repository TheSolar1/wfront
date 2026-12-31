// Service worker de WFront : seulement les alertes « on vous attaque »
// quand le jeu est ferme. Il ne garde aucun fichier en memoire.
const USUELS = { US: 'United States', GB: 'United Kingdom', CD: 'DR Congo', CG: 'Congo' };

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', e => e.waitUntil(self.clients.claim()));

self.addEventListener('push', e => {
  let d = {};
  try { d = e.data.json(); } catch { /* message sans contenu */ }
  const en = d.langue === 'en';
  let texte = d.texte || '', pays = d.pays || '';
  if (en) {
    let noms;
    try { noms = new Intl.DisplayNames(['en'], { type: 'region' }); } catch { /* noms laisses tels quels */ }
    for (const [nom, code] of (d.noms || []).sort((a, b) => b[0].length - a[0].length)) {
      if (!/^[A-Z]{2}$/i.test(code)) continue;
      const n = USUELS[code.toUpperCase()] || noms?.of(code.toUpperCase()) || nom;
      texte = texte.split(nom).join(n);
      if (pays === nom) pays = n;
    }
  }
  const quoi = d.essai ? (en ? 'test alert' : 'alerte d\'essai') : (en ? 'you are under attack!' : 'on vous attaque !');
  e.waitUntil(self.registration.showNotification(`WFront${pays ? ' · ' + pays : ''} : ${quoi}`.replace(' : ', en ? ': ' : ' : '), {
    body: texte, icon: 'static/img/alerte-192.png', badge: 'static/img/badge-96.png', tag: 'wf-attaque', renotify: true, vibrate: [180, 80, 180], data: { case: d.case ?? null },
  }));
});

self.addEventListener('notificationclick', e => {
  e.notification.close();
  const c = e.notification.data?.case;
  e.waitUntil((async () => {
    const jeu = new URL('jeu', self.registration.scope).href;
    for (const f of await self.clients.matchAll({ type: 'window', includeUncontrolled: true })) {
      if (f.url.startsWith(jeu)) { f.postMessage({ voir: c }); return f.focus(); }
    }
    return self.clients.openWindow(jeu + (c != null ? '?case=' + c : ''));
  })());
});
