// ══════════════════════════════════════════════════════════════════
// gazette.rs — Le Front, journal quotidien du monde
//
// - Chaque nouvelle mondiale (evenement sans destinataire) est notee.
// - A 6 h (UTC), la redaction en fait une edition : la une, les articles,
//   les breves et les chiffres du jour, tires de ce que les joueurs ont
//   vraiment fait (guerres, records, scandales...).
// - Archives des guerres : qui, quand, combien de provinces, qui a gagne.
// ══════════════════════════════════════════════════════════════════

use crate::jeu::Bilan;
use crate::monde::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

const JOUR: i64 = 86_400;
/// Heure de parution (UTC) : 7 h ou 8 h en France.
pub const PARUTION: i64 = 6 * 3600;
/// Editions gardees en archive.
const ARCHIVES: usize = 30;
const FAITS_MAX: usize = 400;
const GUERRES_MAX: usize = 400;
const ARTICLES_MAX: usize = 7;
const BREVES_MAX: usize = 10;

#[derive(Serialize, Deserialize, Clone)]
pub struct Fait {
    pub t: i64,
    pub genre: String,
    pub texte: String,
    pub case: Option<usize>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Article {
    pub genre: String,
    pub titre: String,
    /// Phrases (traduites une a une par le client).
    pub texte: Vec<String>,
    pub case: Option<usize>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Edition {
    pub numero: u32,
    pub t: i64,
    /// Le premier article fait la une.
    pub articles: Vec<Article>,
    pub breves: Vec<String>,
    pub chiffres: Vec<(String, f64)>,
}

/// Etat d'une nation a la derniere edition.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Cliche {
    pub cases: u32,
    pub detruites: f64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Guerre {
    pub a: u32,
    pub b: u32,
    pub nom_a: String,
    pub nom_b: String,
    pub debut: i64,
    /// 0 : en cours.
    pub fin: i64,
    /// Provinces prises par a, par b.
    pub prises: [u32; 2],
    /// Provinces prises a la derniere edition.
    #[serde(default)]
    pub vues: [u32; 2],
    /// La nation aneantie, s'il y en a une.
    #[serde(default)]
    pub aneanti: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Gazette {
    /// Jour de la derniere edition (0 : jamais).
    #[serde(default)]
    pub jour: i64,
    #[serde(default)]
    pub numero: u32,
    #[serde(default)]
    pub editions: Vec<Edition>,
    #[serde(default)]
    pub faits: Vec<Fait>,
    #[serde(default)]
    pub avant: BTreeMap<u32, Cliche>,
    /// Records du monde : (valeur, detenteur).
    #[serde(default)]
    pub records: BTreeMap<String, (f64, String)>,
    #[serde(default)]
    pub guerres: Vec<Guerre>,
}

/// Une rubrique : les nouvelles qui contiennent ce motif font un article.
/// (motif, importance, genre, titre, chapeau)
const RUBRIQUES: &[(&str, u32, &str, &str, &str)] = &[
    ("milliers de morts", 100, "nucleaire", "Le monde sous le choc nucléaire", "L'arme que chacun redoutait a servi. Les secours parlent de scènes de fin du monde."),
    ("a été rayé de la carte", 95, "guerre", "Une nation disparaît", "Son drapeau a été descendu une dernière fois. Le monde compte un pays de moins."),
    ("est tombée aux mains de", 90, "guerre", "Une capitale est tombée", "Les chars sont entrés en ville au petit matin. Le gouvernement cherche un refuge."),
    ("a violé l'interdiction de l'arme nucléaire", 85, "scandale", "Scandale : l'interdiction nucléaire bafouée", "Les ambassadeurs ont quitté la salle. Les sanctions sont immédiates."),
    ("Accident nucléaire en", 84, "nucleaire", "Catastrophe dans une centrale", "Les habitants fuient sous le vent. Des experts dénoncent une centrale mise en service sans les technologies nécessaires."),
    ("proclame son indépendance", 76, "guerre", "Un vassal se soulève", "Il payait tribut, il prend les armes."),
    ("Le monde condamne", 74, "scandale", "Scandale : un géant s'attaque à plus petit que lui", "Les capitales du monde entier protestent d'une seule voix."),
    ("achève un grand projet mondial", 72, "projet", "Un grand projet mondial est achevé", "Des années de travaux, et la foule pour l'inauguration."),
    ("a été intercepté en vol", 70, "nucleaire", "Le pire évité de justesse", "Des millions de personnes ont vu l'éclair dans le ciel, et rien n'est tombé."),
    ("impose un blocus maritime", 62, "guerre", "Des ports sous blocus", "Les cargos font demi-tour, les prix montent sur les quais."),
    ("prennent leur indépendance en", 60, "guerre", "Des rebelles l'emportent", "L'armée n'est pas venue à temps."),
    ("s'empare d'un grand projet", 58, "guerre", "Un grand projet change de mains", "Le vainqueur a hissé son drapeau sur le chantier de son rival."),
    ("Une révolte éclate en", 52, "scandale", "La rue se soulève", "Barricades, fumées, slogans : le pouvoir a trois jours pour ramener le calme."),
    ("décrète un embargo contre", 50, "diplomatie", "Guerre commerciale", "Les marchandises restent aux frontières."),
    ("lance un satellite", 48, "science", "La course à l'espace continue", "Le décollage a été suivi en direct par tout un pays."),
    ("fonde un nouveau bloc", 46, "diplomatie", "Une nouvelle alliance voit le jour", "Les chancelleries refont leurs calculs."),
    ("adoptée par", 44, "diplomatie", "Le Conseil mondial a tranché", "Les nations se sont prononcées."),
    ("signent un accord commercial", 34, "diplomatie", "Le commerce rapproche les nations", "Poignées de main et stylos en or."),
    ("Une nouvelle nation voit le jour", 32, "diplomatie", "De nouveaux dirigeants entrent en scène", "Les voisins observent, les diplomates préparent leurs cartes de visite."),
    ("renaît de ses cendres", 32, "diplomatie", "Une nation renaît", "On la croyait perdue."),
];

fn jour_de(t: i64) -> i64 {
    (t - PARUTION).div_euclid(JOUR)
}

/// Note une nouvelle mondiale pour la prochaine edition.
pub fn noter(m: &mut Monde, genre: &str, texte: &str, case: Option<usize>) {
    let f = &mut m.gazette.faits;
    if f.len() >= FAITS_MAX {
        f.remove(0);
    }
    f.push(Fait { t: chrono::Utc::now().timestamp(), genre: genre.into(), texte: texte.into(), case });
}

pub fn evoluer(m: &mut Monde, bl: &HashMap<u32, Bilan>, dt: f64) {
    if m.gazette.jour > 0 && (m.temps / 20.0).floor() == ((m.temps - dt) / 20.0).floor() {
        return;
    }
    let maint = chrono::Utc::now().timestamp();
    suivre_guerres(m, maint);
    avancer(m, bl, maint);
}

/// Archives des guerres : les relations du moment comparees aux guerres
/// notees. Une guerre nouvelle s'ouvre, une guerre finie se referme.
pub fn suivre_guerres(m: &mut Monde, maint: i64) {
    let en_cours: Vec<(u32, u32, i64, [u32; 2])> = m
        .relations
        .iter()
        .filter(|(_, r)| r.etat == Etat::Guerre)
        .filter_map(|(k, r)| {
            let (a, b) = k.split_once('-')?;
            Some((a.parse().ok()?, b.parse().ok()?, r.depuis, r.prises))
        })
        .collect();
    let vives: HashSet<(u32, u32)> = en_cours.iter().map(|x| (x.0, x.1)).collect();
    for (a, b, depuis, prises) in en_cours {
        match m.gazette.guerres.iter_mut().find(|g| g.fin == 0 && g.a == a && g.b == b) {
            Some(g) => g.prises = prises,
            None => {
                let (nom_a, nom_b) = (m.nom_pays(a), m.nom_pays(b));
                m.gazette.guerres.push(Guerre { a, b, nom_a, nom_b, debut: depuis, fin: 0, prises, vues: [0; 2], aneanti: None });
            }
        }
    }
    let mort = |id: u32| m.pays.get(&id).map(|p| p.elimine).unwrap_or(true);
    for g in m.gazette.guerres.iter_mut().filter(|g| g.fin == 0 && !vives.contains(&(g.a, g.b))) {
        g.fin = maint;
        g.aneanti = [g.a, g.b].into_iter().find(|&x| mort(x));
    }
    let trop = m.gazette.guerres.len().saturating_sub(GUERRES_MAX);
    if trop > 0 {
        m.gazette.guerres.drain(..trop);
    }
}

fn avancer(m: &mut Monde, bl: &HashMap<u32, Bilan>, maint: i64) {
    let j = jour_de(maint);
    if m.gazette.jour == j || m.pays.values().all(|p| p.elimine) {
        return;
    }
    if m.gazette.jour == 0 {
        // Premier numero : les nouvelles des dernieres 24 h.
        let depuis = (maint - JOUR) * 1000;
        m.gazette.faits = m
            .evenements
            .iter()
            .filter(|e| e.pays.is_none() && e.t >= depuis)
            .map(|e| Fait { t: e.t / 1000, genre: e.genre.clone(), texte: e.texte.clone(), case: e.case })
            .collect();
    }
    m.gazette.jour = j;
    paraitre(m, bl, maint);
}

/// Compose l'edition du jour et remet les compteurs a zero.
fn paraitre(m: &mut Monde, bl: &HashMap<u32, Bilan>, maint: i64) {
    let depuis = maint - JOUR;
    let mut l: Vec<(u32, Article)> = Vec::new();
    let mut pris: HashSet<usize> = HashSet::new();
    let premier = m.gazette.avant.is_empty();

    // ── Les nouvelles, rubrique par rubrique ──
    for &(motif, poids, genre, titre, chapeau) in RUBRIQUES {
        let v: Vec<usize> = (0..m.gazette.faits.len()).filter(|k| !pris.contains(k) && m.gazette.faits[*k].texte.contains(motif)).collect();
        if v.is_empty() {
            continue;
        }
        let mut texte = vec![chapeau.to_string()];
        // Du plus recent au plus ancien, sans se repeter.
        let mut dits: Vec<&str> = Vec::new();
        for &k in v.iter().rev() {
            let t = m.gazette.faits[k].texte.as_str();
            if !dits.contains(&t) {
                dits.push(t);
            }
        }
        texte.extend(dits.iter().take(3).map(|t| t.to_string()));
        if dits.len() > 3 {
            texte.push(format!("Et ce n'est pas tout : {} nouvelles de ce genre dans la journée.", dits.len()));
        }
        let case = v.iter().rev().find_map(|&k| m.gazette.faits[k].case);
        l.push((poids, Article { genre: genre.into(), titre: titre.into(), texte, case }));
        pris.extend(v);
    }

    // ── Guerres : declarations, paix, front le plus actif ──
    let cap = |id: u32| m.pays.get(&id).filter(|p| !p.elimine).map(|p| p.capitale);
    let g = &m.gazette.guerres;
    let nouvelles: Vec<&Guerre> = g.iter().filter(|x| x.debut >= depuis).collect();
    if let Some(x) = nouvelles.last() {
        let titre = if nouvelles.len() == 1 { format!("{} et {} entrent en guerre", x.nom_a, x.nom_b) } else { format!("{} guerres éclatent en une journée", nouvelles.len()) };
        let mut texte = vec!["Les ambassades ferment, les réservistes sont rappelés.".to_string()];
        texte.extend(nouvelles.iter().rev().take(4).map(|x| format!("{} contre {} : les combats ont commencé.", x.nom_a, x.nom_b)));
        l.push((88, Article { genre: "guerre".into(), titre, texte, case: cap(x.b).or(cap(x.a)) }));
    }
    for x in g.iter().filter(|x| x.fin >= depuis && x.aneanti.is_none()).take(2) {
        let texte = vec![
            "Les armes se taisent, les familles attendent les trains du retour.".to_string(),
            format!("Provinces prises : {} pour {}, {} pour {}.", x.prises[0], x.nom_a, x.prises[1], x.nom_b),
        ];
        l.push((80, Article { genre: "paix".into(), titre: format!("La paix entre {} et {}", x.nom_a, x.nom_b), texte, case: cap(x.a) }));
    }
    let avance = |x: &Guerre| (x.prises[0] + x.prises[1]).saturating_sub(x.vues[0] + x.vues[1]);
    if let Some(x) = g.iter().filter(|x| x.fin == 0 && x.debut < depuis && avance(x) > 0).max_by_key(|x| avance(x)) {
        let (da, db) = (x.prises[0].saturating_sub(x.vues[0]), x.prises[1].saturating_sub(x.vues[1]));
        let (nom, n, autre) = if da >= db { (&x.nom_a, da, &x.nom_b) } else { (&x.nom_b, db, &x.nom_a) };
        let texte = vec![
            format!("Jour {} de la guerre entre {} et {}.", (maint - x.debut) / JOUR + 1, x.nom_a, x.nom_b),
            format!("{} a pris {} provinces depuis hier.", nom, n),
        ];
        l.push((68, Article { genre: "guerre".into(), titre: format!("{} avance face à {}", nom, autre), texte, case: cap(x.a) }));
    }

    // ── Comparaison avec la veille ──
    let vivants: Vec<&Pays> = m.pays.values().filter(|p| !p.elimine).collect();
    let cases = |p: &Pays| bl.get(&p.id).map(|b| b.cases as u32).unwrap_or(0);
    if !premier {
        let ecart = |p: &Pays| m.gazette.avant.get(&p.id).map(|a| cases(p) as i64 - a.cases as i64).unwrap_or(0);
        if let Some(p) = vivants.iter().max_by_key(|p| ecart(p)).filter(|p| ecart(p) >= 20) {
            l.push((56, Article {
                genre: "territoire".into(),
                titre: format!("{} étend son territoire", p.nom),
                texte: vec![format!("{} provinces de plus en une journée : le pays en compte maintenant {}.", ecart(p), cases(p))],
                case: Some(p.capitale),
            }));
        }
        if let Some(p) = vivants.iter().min_by_key(|p| ecart(p)).filter(|p| ecart(p) <= -20) {
            l.push((54, Article {
                genre: "territoire".into(),
                titre: format!("{} recule", p.nom),
                texte: vec![format!("{} provinces perdues en une journée. Il en reste {}.", -ecart(p), cases(p)), "Le gouvernement parle d'un « repli stratégique ».".into()],
                case: Some(p.capitale),
            }));
        }
    }

    // ── Scandales : l'opinion au plus bas ──
    if let Some(p) = vivants.iter().filter(|p| p.opinion < 40.0).min_by(|a, b| a.opinion.total_cmp(&b.opinion)) {
        let mut texte = vec![format!("Selon notre sondage, {} % seulement des habitants font encore confiance à leur dirigeant, {}.", p.opinion.round(), p.joueur)];
        if p.greve {
            texte.push("Les usines tournent au ralenti : le pays est en grève.".into());
        }
        if p.tva > 0.3 {
            texte.push(format!("Au cœur de la colère : une TVA à {} %.", (p.tva * 100.0).round()));
        }
        l.push((64, Article { genre: "scandale".into(), titre: format!("Scandale : la colère gronde en {}", p.nom), texte, case: Some(p.capitale) }));
    }

    // ── Records du monde ──
    let mut records: Vec<(&str, f64, String, usize)> = Vec::new();
    let mut plus = |cle: &'static str, f: &dyn Fn(&Pays) -> f64| {
        if let Some(p) = vivants.iter().max_by(|a, b| f(a).total_cmp(&f(b))) {
            records.push((cle, f(p).round(), p.nom.clone(), p.capitale));
        }
    };
    plus("territoire", &|p| cases(p) as f64);
    plus("population", &|p| p.sync);
    plus("combats", &|p| p.stats.combats_gagnes as f64);
    let mut battus = m.gazette.records.clone();
    for (cle, v, nom, case) in records {
        let ancien = battus.get(cle).cloned();
        if v <= 0.0 || ancien.as_ref().map(|a| v <= a.0).unwrap_or(false) {
            continue;
        }
        battus.insert(cle.into(), (v, nom.clone()));
        let Some((av, an)) = ancien else { continue };
        // Une nouvelle seulement si le record change de mains ou bondit.
        if an == nom && v < av * 1.05 {
            continue;
        }
        let (titre, phrase) = match cle {
            "territoire" => (format!("Record : {} est le plus grand pays de l'histoire", nom), format!("Avec {} provinces, il dépasse l'ancien record de {}.", v, an)),
            "population" => (format!("Record : {} n'a jamais compté autant d'habitants", nom), format!("{} habitants : l'ancien record appartenait à {}.", v, an)),
            _ => (format!("Record : aucune armée n'a gagné autant de combats que celle de {}", nom), format!("{} combats gagnés : l'ancien record appartenait à {}.", v, an)),
        };
        l.push((if an == nom { 42 } else { 66 }, Article { genre: "record".into(), titre, texte: vec![phrase], case: Some(case) }));
    }

    if l.is_empty() {
        l.push((0, Article {
            genre: "calme".into(),
            titre: "Le monde retient son souffle".into(),
            texte: vec!["Pas une guerre de plus, pas un scandale : les généraux jouent aux cartes et les ministres rentrent dîner chez eux.".into(), "Notre rédaction, elle, se méfie toujours du calme.".into()],
            case: None,
        }));
    }
    l.sort_by(|a, b| b.0.cmp(&a.0));
    l.truncate(ARTICLES_MAX);

    // ── Breves et chiffres ──
    let mut breves: Vec<String> = Vec::new();
    for (k, f) in m.gazette.faits.iter().enumerate().rev() {
        // Les declarations de guerre et la paix ont deja leur article.
        if breves.len() < BREVES_MAX && !pris.contains(&k) && !f.texte.contains("déclare la guerre à") && !f.texte.starts_with("Paix signée") && !breves.contains(&f.texte) {
            breves.push(f.texte.clone());
        }
    }
    let detruites: f64 = m.pays.values().map(|p| p.stats.unites_detruites).sum();
    let avant: f64 = m.gazette.avant.values().map(|a| a.detruites).sum();
    let prises: u32 = g.iter().map(avance).sum();
    let mut chiffres = vec![
        ("Nations".to_string(), vivants.len() as f64),
        ("Guerres en cours".to_string(), g.iter().filter(|x| x.fin == 0).count() as f64),
        ("Provinces prises".to_string(), prises as f64),
    ];
    if !premier {
        chiffres.push(("Puissance militaire détruite".to_string(), (detruites - avant).max(0.0).round()));
    }

    let cliches = m.pays.values().map(|p| (p.id, Cliche { cases: cases(p), detruites: p.stats.unites_detruites })).collect();
    let gz = &mut m.gazette;
    gz.numero += 1;
    gz.editions.insert(0, Edition { numero: gz.numero, t: maint, articles: l.into_iter().map(|x| x.1).collect(), breves, chiffres });
    gz.editions.truncate(ARCHIVES);
    gz.avant = cliches;
    gz.records = battus;
    gz.faits.clear();
    for x in gz.guerres.iter_mut() {
        x.vues = x.prises;
    }
}

/// Fiche publique d'une nation : palmares, guerres, courbes. `publics` est
/// la derniere vue publique du monde (scores deja calcules).
pub fn profil(m: &Monde, publics: &Value, id: u32) -> Option<Value> {
    let p = m.pays.get(&id)?;
    let fiche = publics["pays"].as_array()?.iter().find(|x| x["id"] == id)?;
    let score = |x: &Value| x["score"].as_f64().unwrap_or(0.0);
    let rang = publics["pays"].as_array()?.iter().filter(|x| x["elimine"] == false && score(x) > score(fiche)).count() + 1;
    let guerres: Vec<Value> = m
        .gazette
        .guerres
        .iter()
        .rev()
        .filter(|g| g.a == id || g.b == id)
        .take(40)
        .map(|g| {
            let moi = (g.a != id) as usize;
            json!({
                "contre": if moi == 0 { g.b } else { g.a }, "nom": if moi == 0 { &g.nom_b } else { &g.nom_a },
                "debut": g.debut, "fin": g.fin, "prises": g.prises[moi], "perdues": g.prises[1 - moi],
                "issue": if g.fin == 0 { "en_cours" } else if g.aneanti == Some(id) { "defaite" } else if g.aneanti.is_some() { "victoire" }
                    else if g.prises[moi] > g.prises[1 - moi] { "victoire" } else if g.prises[moi] < g.prises[1 - moi] { "defaite" } else { "nulle" },
            })
        })
        .collect();
    let podiums: Vec<Value> = m
        .semaine
        .podiums
        .iter()
        .filter_map(|s| s.rangs.iter().position(|r| r.0 == p.nom && r.1 == p.joueur).map(|k| json!([s.debut, k + 1])))
        .collect();
    // Seulement ce que tout le monde peut deja voir en jeu : population,
    // puissance, territoire (jamais les caisses ni l'armee).
    let histo: Vec<Value> = m
        .histos
        .get(&id)
        .map(|h| h.iter().map(|x| json!([x[0], x.get(1), x.get(11), x.get(12)])).collect())
        .unwrap_or_default();
    let bloc = p.bloc.and_then(|b| m.blocs.get(&b)).map(|b| json!({ "nom": b.nom, "sigle": b.sigle, "couleur": b.couleur }));
    let code = (p.pays_reel as usize).checked_sub(1).and_then(|k| pays_reels().get(k)).map(|x| x.code.clone());
    let medailles: Vec<Value> = crate::strategie::medailles_de(p);
    Some(json!({
        "id": id, "nom": p.nom, "code": code, "joueur": p.joueur, "couleur": p.couleur, "embleme": p.embleme, "devise": p.devise,
        "cree": p.cree, "elimine": p.elimine, "bloc": bloc, "score": fiche["score"], "cases": fiche["cases"], "pop": p.sync.round(),
        "rang": rang, "nations": m.pays.values().filter(|x| !x.elimine).count(), "medailles": medailles, "guerres": guerres, "podiums": podiums,
        "stats": { "combats_gagnes": p.stats.combats_gagnes, "combats_perdus": p.stats.combats_perdus, "unites_detruites": p.stats.unites_detruites.round(),
            "cases_conquises": p.stats.cases_conquises, "missiles_lances": p.stats.missiles_lances },
        "histo": histo,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{fonder, joueur, BASE_ID};
    use crate::jeu::{self, Regles};

    fn monde() -> (Monde, u32, u32) {
        let mut m = Monde::generer(84, 52, 20260925);
        fonder(&mut m, 2, &Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 });
        for p in m.pays.values_mut() {
            p.influence = 500.0;
        }
        let (a, b) = (jeu::pays_du_joueur(&m, BASE_ID).unwrap(), jeu::pays_du_joueur(&m, BASE_ID - 1).unwrap());
        (m, a, b)
    }

    /// Chaque motif doit encore exister dans les textes du jeu.
    #[test]
    fn rubriques_a_jour() {
        let sources = [include_str!("jeu.rs"), include_str!("diplomatie.rs"), include_str!("demographie.rs"), include_str!("marine.rs"), include_str!("vassaux.rs"), include_str!("satellites.rs"), include_str!("equilibre.rs")];
        for r in RUBRIQUES {
            assert!(sources.iter().any(|s| s.contains(r.0)), "motif introuvable : {}", r.0);
        }
    }

    #[test]
    fn une_edition_par_jour_avec_la_guerre_a_la_une() {
        let (mut m, a, b) = monde();
        let r = Regles { protection_s: 0, vitesse: 1.0, monde_reel: false, largeur_monde: 500 };
        jeu::tick(&mut m, 1.0);
        assert_eq!(m.gazette.editions.len(), 1, "premier numero tout de suite");
        jeu::commande(&mut m, &joueur(BASE_ID), &json!({"action": "guerre", "pays": b}), &r).unwrap();
        let bl = jeu::bilans(&m);
        let maint = chrono::Utc::now().timestamp();
        suivre_guerres(&mut m, maint);
        avancer(&mut m, &bl, maint);
        assert_eq!(m.gazette.editions.len(), 1, "pas deux editions le meme jour");
        avancer(&mut m, &bl, maint + JOUR);
        let e = &m.gazette.editions[0];
        assert_eq!((e.numero, m.gazette.editions.len()), (2, 2));
        assert!(e.articles[0].titre.contains("entrent en guerre"), "{}", e.articles[0].titre);
        // Paix : la guerre passe aux archives, avec son vainqueur.
        m.relations.get_mut(&Monde::cle_rel(a, b)).unwrap().prises = if a < b { [5, 2] } else { [2, 5] };
        suivre_guerres(&mut m, maint);
        crate::vassaux::paix(&mut m, a, b);
        suivre_guerres(&mut m, maint + 10);
        let publics = crate::vue::publics(&m, &bl);
        let p = profil(&m, &publics, a).unwrap();
        assert_eq!(p["guerres"][0]["issue"], "victoire");
        assert_eq!(profil(&m, &publics, b).unwrap()["guerres"][0]["issue"], "defaite");
        assert!(profil(&m, &publics, 999).is_none());
        assert!(p.get("res").is_none());
        // Le journal survit a une sauvegarde.
        let m2: Monde = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(m2.gazette.editions.len(), 2);
    }

    #[test]
    fn rien_a_dire_un_jour_calme() {
        let (mut m, _, _) = monde();
        jeu::tick(&mut m, 1.0);
        let bl = jeu::bilans(&m);
        avancer(&mut m, &bl, chrono::Utc::now().timestamp() + 2 * JOUR);
        assert_eq!(m.gazette.editions[0].articles[0].genre, "calme");
    }
}
