// Fichier fabrique par outils/langue/fabriquer.js : ne pas modifier a la main.
// Page publique d'un joueur : /pays/12 (sans compte).
import { chargerFiche, rendreFiche } from './gazette.js';

const el = document.getElementById('wf-fiche');
const id = +location.pathname.split('/').pop();
const langue = document.querySelector('.wf-langue');
if (langue && id) langue.href += '&vers=pays/' + id;
const f = await chargerFiche(id);
if (f) { document.title = `${f.nom} · WFront`; el.innerHTML = rendreFiche(f); }
else el.innerHTML = '<p class="wf-aide">This country does not exist (any more).</p>';
