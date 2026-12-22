//! Commandes exposées à l'interface. Toute la logique est dans `skrivagner-core` ;
//! ici, on ne fait que garder le roman ouvert en mémoire et traduire les erreurs.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use skrivagner_core::export::{self, Format};
use skrivagner_core::grammalecte::{self, Faute, Grammalecte};
use skrivagner_core::ia::local::{EtatServeur, Local};
use skrivagner_core::ia::{Action, Assistant, Contexte, Reponse};
use skrivagner_core::instantanes::{Instantane, VueInstantane};
use skrivagner_core::mentions::{self, Mention};
use skrivagner_core::projet::{Fiche, Scene, TypeFiche, VueChapitre, VueFiche};
use skrivagner_core::reglages::{Reglages, ReglagesLocal};
use skrivagner_core::stats::{self, Statistiques};
use skrivagner_core::{Projet, typographie};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

struct Etat {
    projet: Mutex<Option<Projet>>,
    reglages: Mutex<Reglages>,
    chemin_reglages: PathBuf,
    /// Serveur Grammalecte lancé par Skrivagner, arrêté à la fermeture.
    serveur_grammalecte: Mutex<Option<grammalecte::Serveur>>,
}

type R<T> = Result<T, String>;

impl Etat {
    fn reglages(&self) -> Reglages {
        self.reglages.lock().map(|r| r.clone()).unwrap_or_default()
    }

    fn avec<T>(&self, f: impl FnOnce(&mut Projet) -> skrivagner_core::Resultat<T>) -> R<T> {
        let mut garde = self
            .projet
            .lock()
            .map_err(|_| "état verrouillé".to_string())?;
        let projet = garde.as_mut().ok_or("aucun roman ouvert")?;
        f(projet).map_err(|e| e.to_string())
    }
}

#[derive(Serialize)]
struct InfosProjet {
    chronologie: Vec<String>,
    titre: String,
    auteur: String,
    dossier: PathBuf,
    types_fiches: Vec<TypeFiche>,
    objectif_mots: Option<u32>,
}

fn infos(p: &Projet) -> InfosProjet {
    InfosProjet {
        chronologie: p.manifeste.chronologie.clone(),
        titre: p.manifeste.titre.clone(),
        auteur: p.manifeste.auteur.clone(),
        dossier: p.racine().to_path_buf(),
        types_fiches: p.manifeste.types_fiches.clone(),
        objectif_mots: p.manifeste.objectif_mots,
    }
}

// -- Projet -----------------------------------------------------------------

#[tauri::command]
fn creer_projet(
    etat: State<Etat>,
    dossier: PathBuf,
    titre: String,
    auteur: String,
) -> R<InfosProjet> {
    let p = Projet::creer(&dossier, &titre, &auteur).map_err(|e| e.to_string())?;
    let i = infos(&p);
    *etat.projet.lock().map_err(|e| e.to_string())? = Some(p);
    Ok(i)
}

#[tauri::command]
fn ouvrir_projet(etat: State<Etat>, dossier: PathBuf) -> R<InfosProjet> {
    let p = Projet::ouvrir(&dossier).map_err(|e| e.to_string())?;
    let i = infos(&p);
    *etat.projet.lock().map_err(|e| e.to_string())? = Some(p);
    Ok(i)
}

#[tauri::command]
fn infos_projet(etat: State<Etat>) -> R<InfosProjet> {
    etat.avec(|p| Ok(infos(p)))
}

// -- Récit ------------------------------------------------------------------

#[tauri::command]
fn arbre(etat: State<Etat>) -> R<Vec<VueChapitre>> {
    etat.avec(|p| p.arbre())
}

#[tauri::command]
fn ajouter_chapitre(etat: State<Etat>, titre: String) -> R<String> {
    etat.avec(|p| p.ajouter_chapitre(&titre))
}

#[tauri::command]
fn renommer_chapitre(etat: State<Etat>, id: String, titre: String) -> R<()> {
    etat.avec(|p| p.renommer_chapitre(&id, &titre))
}

#[tauri::command]
fn supprimer_chapitre(etat: State<Etat>, id: String) -> R<()> {
    etat.avec(|p| p.supprimer_chapitre(&id))
}

#[tauri::command]
fn deplacer_chapitre(etat: State<Etat>, id: String, index: usize) -> R<()> {
    etat.avec(|p| p.deplacer_chapitre(&id, index))
}

#[tauri::command]
fn ajouter_scene(etat: State<Etat>, chapitre: String, titre: String) -> R<String> {
    etat.avec(|p| p.ajouter_scene(&chapitre, &titre))
}

#[tauri::command]
fn lire_scene(etat: State<Etat>, id: String) -> R<Scene> {
    etat.avec(|p| p.lire_scene(&id))
}

#[tauri::command]
fn ecrire_scene(etat: State<Etat>, scene: Scene) -> R<()> {
    etat.avec(|p| p.ecrire_scene(&scene))
}

#[tauri::command]
fn deplacer_scene(etat: State<Etat>, id: String, chapitre: String, index: usize) -> R<()> {
    etat.avec(|p| p.deplacer_scene(&id, &chapitre, index))
}

#[tauri::command]
fn supprimer_scene(etat: State<Etat>, id: String) -> R<()> {
    etat.avec(|p| p.supprimer_scene(&id))
}

#[tauri::command]
fn definir_chronologie(etat: State<Etat>, elements: Vec<String>) -> R<()> {
    etat.avec(|p| p.definir_chronologie(elements))
}

// -- Instantanés ------------------------------------------------------------

#[tauri::command]
fn creer_instantane(etat: State<Etat>, scene: String, nom: String) -> R<VueInstantane> {
    etat.avec(|p| p.creer_instantane(&scene, &nom))
}

#[tauri::command]
fn instantane_automatique(etat: State<Etat>, scene: String) -> R<Option<VueInstantane>> {
    etat.avec(|p| p.instantane_automatique(&scene))
}

#[tauri::command]
fn lister_instantanes(etat: State<Etat>, scene: String) -> R<Vec<VueInstantane>> {
    etat.avec(|p| p.lister_instantanes(&scene))
}

#[tauri::command]
fn lire_instantane(etat: State<Etat>, scene: String, id: String) -> R<Instantane> {
    etat.avec(|p| p.lire_instantane(&scene, &id))
}

#[tauri::command]
fn restaurer_instantane(etat: State<Etat>, scene: String, id: String) -> R<()> {
    etat.avec(|p| p.restaurer_instantane(&scene, &id))
}

#[tauri::command]
fn supprimer_instantane(etat: State<Etat>, scene: String, id: String) -> R<()> {
    etat.avec(|p| p.supprimer_instantane(&scene, &id))
}

// -- Fiches -----------------------------------------------------------------

#[tauri::command]
fn lister_fiches(etat: State<Etat>) -> R<Vec<VueFiche>> {
    etat.avec(|p| p.lister_fiches())
}

#[tauri::command]
fn creer_fiche(etat: State<Etat>, type_fiche: String, nom: String) -> R<Fiche> {
    etat.avec(|p| p.creer_fiche(&type_fiche, &nom))
}

#[tauri::command]
fn lire_fiche(etat: State<Etat>, type_fiche: String, id: String) -> R<Fiche> {
    etat.avec(|p| p.lire_fiche(&type_fiche, &id))
}

#[tauri::command]
fn ecrire_fiche(etat: State<Etat>, fiche: Fiche) -> R<()> {
    etat.avec(|p| p.ecrire_fiche(&fiche))
}

#[tauri::command]
fn supprimer_fiche(etat: State<Etat>, type_fiche: String, id: String) -> R<()> {
    etat.avec(|p| p.supprimer_fiche(&type_fiche, &id))
}

#[tauri::command]
fn ajouter_type_fiche(etat: State<Etat>, libelle: String, champs: Vec<String>) -> R<TypeFiche> {
    etat.avec(|p| p.ajouter_type_fiche(&libelle, champs))
}

// -- Outils d'écriture ------------------------------------------------------

#[tauri::command]
fn statistiques(texte: String) -> Statistiques {
    stats::compter(&texte)
}

#[tauri::command]
fn statistiques_roman(etat: State<Etat>) -> R<Statistiques> {
    etat.avec(|p| {
        Ok(p.scenes_ordonnees()?
            .iter()
            .map(|s| stats::compter(&s.texte))
            .fold(Statistiques::default(), |a, b| a + b))
    })
}

#[tauri::command]
fn corriger_typographie(texte: String) -> String {
    typographie::corriger(&texte)
}

#[tauri::command]
fn mentions(etat: State<Etat>, texte: String) -> R<Vec<Mention>> {
    etat.avec(|p| Ok(mentions::detecter(&texte, &p.fiches()?)))
}

// -- Export -----------------------------------------------------------------

#[tauri::command]
async fn exporter(etat: State<'_, Etat>, format: Format, destination: PathBuf) -> R<()> {
    let projet = etat.avec(|p| Ok(p.clone()))?;
    // La mise en page d'un PDF peut prendre un moment : hors du fil de l'interface.
    tauri::async_runtime::spawn_blocking(move || export::exporter(&projet, format, &destination))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

// -- Réglages --------------------------------------------------------------

#[tauri::command]
fn lire_reglages(etat: State<Etat>) -> Reglages {
    etat.reglages()
}

#[tauri::command]
fn ecrire_reglages(etat: State<Etat>, reglages: Reglages) -> R<()> {
    reglages
        .enregistrer(&etat.chemin_reglages)
        .map_err(|e| e.to_string())?;
    *etat.reglages.lock().map_err(|e| e.to_string())? = reglages;
    demarrer_grammalecte(&etat);
    Ok(())
}

/// Vérifie la connexion au serveur local avec des réglages pas encore enregistrés.
#[tauri::command]
async fn sonder_ia_locale(local: ReglagesLocal) -> R<EtatServeur> {
    Local::nouveau(&local)
        .map_err(|e| e.to_string())?
        .sonder()
        .await
        .map_err(|e| e.to_string())
}

// -- Grammalecte ------------------------------------------------------------

#[tauri::command]
async fn sonder_grammalecte(url: String) -> R<()> {
    Grammalecte::nouveau(&url)
        .map_err(|e| e.to_string())?
        .sonder()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn verifier_grammaire(etat: State<'_, Etat>, paragraphes: Vec<String>) -> R<Vec<Faute>> {
    let reglages = etat.reglages().grammalecte;
    if !reglages.actif {
        return Ok(Vec::new());
    }
    // Les noms du roman (personnages, lieux, lexique…) ne sont pas des fautes.
    let noms = etat
        .avec(|p| Ok(mentions::vocabulaire(&p.fiches()?)))
        .unwrap_or_default();
    Grammalecte::nouveau(&reglages.url)
        .map_err(|e| e.to_string())?
        .ignorer(noms)
        .verifier(&paragraphes)
        .await
        .map_err(|e| e.to_string())
}

/// Lance le serveur Grammalecte si un dossier d'installation est réglé.
fn demarrer_grammalecte(etat: &Etat) {
    let r = etat.reglages().grammalecte;
    let Ok(mut serveur) = etat.serveur_grammalecte.lock() else {
        return;
    };
    // Abandonner l'ancien serveur l'arrête.
    serveur.take();
    let port = r.port();
    let Some(dossier) = r.dossier.filter(|d| r.actif && !d.trim().is_empty()) else {
        return;
    };
    // Un serveur écoute déjà (lancé à la main, ou resté d'une session interrompue) :
    // on s'en sert plutôt que d'échouer sur un port occupé.
    let adresse = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    if std::net::TcpStream::connect_timeout(&adresse, std::time::Duration::from_millis(300)).is_ok()
    {
        log::info!("un serveur écoute déjà sur le port {port} : Grammalecte n'est pas relancé");
        return;
    }
    match grammalecte::Serveur::lancer(std::path::Path::new(dossier.trim()), port) {
        Ok(s) => {
            log::info!("Grammalecte lancé (pid {}) sur le port {port}", s.pid());
            *serveur = Some(s);
        }
        Err(e) => log::warn!("impossible de lancer Grammalecte : {e}"),
    }
}

// -- Assistant IA -----------------------------------------------------------

#[derive(Clone, Serialize)]
struct FragmentIa<'a> {
    requete: u32,
    texte: &'a str,
}

/// Interroge l'assistant sur la scène en cours. Le texte de la réponse arrive par
/// l'événement `ia-fragment` ; la réponse complète est renvoyée à la fin.
#[tauri::command]
async fn demander_ia(
    app: AppHandle,
    etat: State<'_, Etat>,
    requete: u32,
    action: Action,
    titre_scene: String,
    texte_scene: String,
    selection: Option<String>,
) -> R<Reponse> {
    // On prépare le contexte avant tout appel réseau, pour ne pas garder le verrou.
    let contexte = etat.avec(|p| {
        let toutes = p.fiches()?;
        let presentes = mentions::detecter(&texte_scene, &toutes);
        let fiches = toutes
            .into_iter()
            .filter(|f| {
                presentes
                    .iter()
                    .any(|m| m.id == f.id && m.type_fiche == f.type_fiche)
            })
            .collect();
        Ok(Contexte {
            titre_roman: p.manifeste.titre.clone(),
            titre_scene,
            texte_scene,
            selection,
            fiches,
        })
    })?;

    let assistant = Assistant::depuis_reglages(&etat.reglages().ia).map_err(|e| e.to_string())?;
    assistant
        .demander(&action, &contexte, |texte| {
            let _ = app.emit("ia-fragment", FragmentIa { requete, texte });
        })
        .await
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let chemin_reglages = app.path().app_config_dir()?.join("reglages.json");
            let reglages = Reglages::charger(&chemin_reglages).unwrap_or_else(|e| {
                log::warn!("réglages illisibles, valeurs par défaut : {e}");
                Reglages::default()
            });
            let etat = Etat {
                projet: Mutex::new(None),
                reglages: Mutex::new(reglages),
                chemin_reglages,
                serveur_grammalecte: Mutex::new(None),
            };
            demarrer_grammalecte(&etat);
            app.manage(etat);
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            creer_projet,
            ouvrir_projet,
            infos_projet,
            arbre,
            ajouter_chapitre,
            renommer_chapitre,
            supprimer_chapitre,
            deplacer_chapitre,
            ajouter_scene,
            lire_scene,
            ecrire_scene,
            deplacer_scene,
            supprimer_scene,
            definir_chronologie,
            creer_instantane,
            instantane_automatique,
            lister_instantanes,
            lire_instantane,
            restaurer_instantane,
            supprimer_instantane,
            exporter,
            lire_reglages,
            ecrire_reglages,
            sonder_ia_locale,
            sonder_grammalecte,
            verifier_grammaire,
            lister_fiches,
            creer_fiche,
            lire_fiche,
            ecrire_fiche,
            supprimer_fiche,
            ajouter_type_fiche,
            statistiques,
            statistiques_roman,
            corriger_typographie,
            mentions,
            demander_ia,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de démarrer Skrivagner")
        .run(|app, evenement| {
            if let RunEvent::Exit = evenement
                && let Some(etat) = app.try_state::<Etat>()
                && let Ok(mut s) = etat.serveur_grammalecte.lock()
            {
                s.take();
            }
        });
}
