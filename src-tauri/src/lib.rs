//! Commandes exposées à l'interface. Toute la logique est dans `skrivagner-core` ;
//! ici, on ne fait que garder le roman ouvert en mémoire et traduire les erreurs.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use skrivagner_core::ai::local::{Local, ServerStatus};
use skrivagner_core::ai::{AiAction, AiReply, Assistant, Context};
use skrivagner_core::dictionary::{self, Dictionary, DictionaryEntry, DictionaryStatus};
use skrivagner_core::export::{self, ExportFormat};
use skrivagner_core::grammalecte::{self, Grammalecte, Issue};
use skrivagner_core::lexicon::{Lexicon, Synonyms};
use skrivagner_core::mentions::{self, Mention};
use skrivagner_core::project::{Card, CardType, CardView, ChapterView, Scene};
use skrivagner_core::settings::{LocalSettings, Settings};
use skrivagner_core::snapshots::{Snapshot, SnapshotView};
use skrivagner_core::stats::{self, Stats};
use skrivagner_core::{Project, typography};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

struct AppState {
    project: Mutex<Option<Project>>,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    /// Serveur Grammalecte lancé par Skrivagner, arrêté à la fermeture.
    grammalecte_server: Mutex<Option<grammalecte::Server>>,
    /// Pont vers le thésaurus de Grammalecte, recréé si le dossier change.
    lexicon: Mutex<Option<Arc<Lexicon>>>,
    /// Base du dictionnaire : `<app_data_dir>/wiktionnaire.sqlite`.
    dictionary_path: PathBuf,
    /// Une seule installation du dictionnaire à la fois.
    installing: AtomicBool,
}

type R<T> = Result<T, String>;

impl AppState {
    fn settings(&self) -> Settings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn with<T>(&self, f: impl FnOnce(&mut Project) -> skrivagner_core::Result<T>) -> R<T> {
        let mut guard = self
            .project
            .lock()
            .map_err(|_| "état verrouillé".to_string())?;
        let project = guard.as_mut().ok_or("aucun roman ouvert")?;
        f(project).map_err(|e| e.to_string())
    }
}

#[derive(Serialize)]
struct ProjectInfo {
    timeline: Vec<String>,
    title: String,
    author: String,
    folder: PathBuf,
    card_types: Vec<CardType>,
    word_goal: Option<u32>,
}

fn info(p: &Project) -> ProjectInfo {
    ProjectInfo {
        timeline: p.manifest.timeline.clone(),
        title: p.manifest.title.clone(),
        author: p.manifest.author.clone(),
        folder: p.root().to_path_buf(),
        card_types: p.manifest.card_types.clone(),
        word_goal: p.manifest.word_goal,
    }
}

// -- Projet -----------------------------------------------------------------

#[tauri::command]
fn create_project(
    state: State<AppState>,
    folder: PathBuf,
    title: String,
    author: String,
) -> R<ProjectInfo> {
    let p = Project::create(&folder, &title, &author).map_err(|e| e.to_string())?;
    let i = info(&p);
    *state.project.lock().map_err(|e| e.to_string())? = Some(p);
    Ok(i)
}

#[tauri::command]
fn open_project(state: State<AppState>, folder: PathBuf) -> R<ProjectInfo> {
    let p = Project::open(&folder).map_err(|e| e.to_string())?;
    let i = info(&p);
    *state.project.lock().map_err(|e| e.to_string())? = Some(p);
    Ok(i)
}

#[tauri::command]
fn project_info(state: State<AppState>) -> R<ProjectInfo> {
    state.with(|p| Ok(info(p)))
}

// -- Récit ------------------------------------------------------------------

#[tauri::command]
fn tree(state: State<AppState>) -> R<Vec<ChapterView>> {
    state.with(|p| p.tree())
}

#[tauri::command]
fn add_chapter(state: State<AppState>, title: String) -> R<String> {
    state.with(|p| p.add_chapter(&title))
}

#[tauri::command]
fn rename_chapter(state: State<AppState>, id: String, title: String) -> R<()> {
    state.with(|p| p.rename_chapter(&id, &title))
}

#[tauri::command]
fn delete_chapter(state: State<AppState>, id: String) -> R<()> {
    state.with(|p| p.delete_chapter(&id))
}

#[tauri::command]
fn move_chapter(state: State<AppState>, id: String, index: usize) -> R<()> {
    state.with(|p| p.move_chapter(&id, index))
}

#[tauri::command]
fn add_scene(state: State<AppState>, chapter: String, title: String) -> R<String> {
    state.with(|p| p.add_scene(&chapter, &title))
}

#[tauri::command]
fn read_scene(state: State<AppState>, id: String) -> R<Scene> {
    state.with(|p| p.read_scene(&id))
}

#[tauri::command]
fn write_scene(state: State<AppState>, scene: Scene) -> R<()> {
    state.with(|p| p.write_scene(&scene))
}

#[tauri::command]
fn move_scene(state: State<AppState>, id: String, chapter: String, index: usize) -> R<()> {
    state.with(|p| p.move_scene(&id, &chapter, index))
}

#[tauri::command]
fn delete_scene(state: State<AppState>, id: String) -> R<()> {
    state.with(|p| p.delete_scene(&id))
}

#[tauri::command]
fn set_timeline(state: State<AppState>, items: Vec<String>) -> R<()> {
    state.with(|p| p.set_timeline(items))
}

// -- Instantanés ------------------------------------------------------------

#[tauri::command]
fn create_snapshot(state: State<AppState>, scene: String, name: String) -> R<SnapshotView> {
    state.with(|p| p.create_snapshot(&scene, &name))
}

#[tauri::command]
fn auto_snapshot(state: State<AppState>, scene: String) -> R<Option<SnapshotView>> {
    state.with(|p| p.auto_snapshot(&scene))
}

#[tauri::command]
fn list_snapshots(state: State<AppState>, scene: String) -> R<Vec<SnapshotView>> {
    state.with(|p| p.list_snapshots(&scene))
}

#[tauri::command]
fn read_snapshot(state: State<AppState>, scene: String, id: String) -> R<Snapshot> {
    state.with(|p| p.read_snapshot(&scene, &id))
}

#[tauri::command]
fn restore_snapshot(state: State<AppState>, scene: String, id: String) -> R<()> {
    state.with(|p| p.restore_snapshot(&scene, &id))
}

#[tauri::command]
fn delete_snapshot(state: State<AppState>, scene: String, id: String) -> R<()> {
    state.with(|p| p.delete_snapshot(&scene, &id))
}

// -- Fiches -----------------------------------------------------------------

#[tauri::command]
fn list_cards(state: State<AppState>) -> R<Vec<CardView>> {
    state.with(|p| p.list_cards())
}

#[tauri::command]
fn create_card(state: State<AppState>, card_type: String, name: String) -> R<Card> {
    state.with(|p| p.create_card(&card_type, &name))
}

#[tauri::command]
fn read_card(state: State<AppState>, card_type: String, id: String) -> R<Card> {
    state.with(|p| p.read_card(&card_type, &id))
}

#[tauri::command]
fn write_card(state: State<AppState>, card: Card) -> R<()> {
    state.with(|p| p.write_card(&card))
}

#[tauri::command]
fn delete_card(state: State<AppState>, card_type: String, id: String) -> R<()> {
    state.with(|p| p.delete_card(&card_type, &id))
}

#[tauri::command]
fn add_card_type(state: State<AppState>, label: String, fields: Vec<String>) -> R<CardType> {
    state.with(|p| p.add_card_type(&label, fields))
}

// -- Outils d'écriture ------------------------------------------------------

#[tauri::command]
fn stats(text: String) -> Stats {
    stats::count(&text)
}

#[tauri::command]
fn novel_stats(state: State<AppState>) -> R<Stats> {
    state.with(|p| {
        Ok(p.ordered_scenes()?
            .iter()
            .map(|s| stats::count(&s.text))
            .fold(Stats::default(), |a, b| a + b))
    })
}

#[tauri::command]
fn fix_typography(text: String) -> String {
    typography::fix(&text)
}

#[tauri::command]
fn mentions(state: State<AppState>, text: String) -> R<Vec<Mention>> {
    state.with(|p| Ok(mentions::detect(&text, &p.cards()?)))
}

// -- Export -----------------------------------------------------------------

#[tauri::command]
async fn export_novel(
    state: State<'_, AppState>,
    format: ExportFormat,
    destination: PathBuf,
) -> R<()> {
    let project = state.with(|p| Ok(p.clone()))?;
    // La mise en page d'un PDF peut prendre un moment : hors du fil de l'interface.
    tauri::async_runtime::spawn_blocking(move || export::export(&project, format, &destination))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

// -- Réglages --------------------------------------------------------------

#[tauri::command]
fn read_settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
fn write_settings(state: State<AppState>, settings: Settings) -> R<()> {
    settings
        .save(&state.settings_path)
        .map_err(|e| e.to_string())?;
    *state.settings.lock().map_err(|e| e.to_string())? = settings;
    start_grammalecte(&state);
    Ok(())
}

/// Vérifie la connexion au serveur local avec des réglages pas encore enregistrés.
#[tauri::command]
async fn probe_local_ai(local: LocalSettings) -> R<ServerStatus> {
    Local::new(&local)
        .map_err(|e| e.to_string())?
        .probe()
        .await
        .map_err(|e| e.to_string())
}

// -- Grammalecte ------------------------------------------------------------

#[tauri::command]
async fn probe_grammalecte(url: String) -> R<()> {
    Grammalecte::new(&url)
        .map_err(|e| e.to_string())?
        .probe()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_grammar(state: State<'_, AppState>, paragraphs: Vec<String>) -> R<Vec<Issue>> {
    let settings = state.settings().grammalecte;
    if !settings.enabled {
        return Ok(Vec::new());
    }
    // Les noms du roman (personnages, lieux, lexique…) ne sont pas des fautes.
    let names = state
        .with(|p| Ok(mentions::vocabulary(&p.cards()?)))
        .unwrap_or_default();
    Grammalecte::new(&settings.url)
        .map_err(|e| e.to_string())?
        .ignore(names)
        .check(&paragraphs)
        .await
        .map_err(|e| e.to_string())
}

/// Lance le serveur Grammalecte si un dossier d'installation est réglé.
fn start_grammalecte(state: &AppState) {
    let s = state.settings().grammalecte;
    let Ok(mut server) = state.grammalecte_server.lock() else {
        return;
    };
    // Abandonner l'ancien serveur l'arrête.
    server.take();
    let port = s.port();
    let Some(folder) = s.folder.filter(|d| s.enabled && !d.trim().is_empty()) else {
        return;
    };
    // Un serveur écoute déjà (lancé à la main, ou resté d'une session interrompue) :
    // on s'en sert plutôt que d'échouer sur un port occupé.
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    if std::net::TcpStream::connect_timeout(&address, std::time::Duration::from_millis(300)).is_ok()
    {
        log::info!("un serveur écoute déjà sur le port {port} : Grammalecte n'est pas relancé");
        return;
    }
    match grammalecte::Server::launch(std::path::Path::new(folder.trim()), port) {
        Ok(s) => {
            log::info!("Grammalecte lancé (pid {}) sur le port {port}", s.pid());
            *server = Some(s);
        }
        Err(e) => log::warn!("impossible de lancer Grammalecte : {e}"),
    }
}

// -- Synonymes et dictionnaire ----------------------------------------------

/// Synonymes du mot et de ses lemmes, par le thésaurus de Grammalecte (même si la
/// correction est désactivée : seul le dossier d'installation compte).
#[tauri::command]
async fn synonyms(state: State<'_, AppState>, word: String) -> R<Synonyms> {
    let folder = state.settings().grammalecte.folder.unwrap_or_default();
    let folder = folder.trim();
    if folder.is_empty() {
        return Err(
            "Indiquez le dossier de Grammalecte dans les Réglages pour les synonymes.".into(),
        );
    }
    let lexicon = {
        let mut guard = state.lexicon.lock().map_err(|e| e.to_string())?;
        match guard.as_ref() {
            Some(l) if l.folder() == std::path::Path::new(folder) => l.clone(),
            // Abandonner l'ancien pont arrête son processus Python.
            _ => guard.insert(Arc::new(Lexicon::new(folder))).clone(),
        }
    };
    // Le premier appel charge Grammalecte (une seconde ou deux) : hors du fil principal.
    tauri::async_runtime::spawn_blocking(move || lexicon.synonyms(&word))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Définitions du mot (liste vide si rien) ; erreur si le dictionnaire n'est pas installé.
#[tauri::command]
async fn define(state: State<'_, AppState>, word: String) -> R<Vec<DictionaryEntry>> {
    let path = state.dictionary_path.clone();
    tauri::async_runtime::spawn_blocking(move || Dictionary::open(&path)?.lookup(&word))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn dictionary_status(state: State<AppState>) -> DictionaryStatus {
    dictionary::status(&state.dictionary_path)
}

/// Télécharge et importe le Wiktionnaire ; la progression arrive par l'événement
/// `dictionary-progress`.
#[tauri::command]
async fn install_dictionary(app: AppHandle, state: State<'_, AppState>) -> R<DictionaryStatus> {
    if state.installing.swap(true, Ordering::SeqCst) {
        return Err("le dictionnaire est déjà en cours d'installation".into());
    }
    let result = dictionary::install(dictionary::SOURCE_URL, &state.dictionary_path, move |p| {
        let _ = app.emit("dictionary-progress", p);
    })
    .await
    .map_err(|e| e.to_string());
    state.installing.store(false, Ordering::SeqCst);
    result
}

#[tauri::command]
fn remove_dictionary(state: State<AppState>) -> R<()> {
    if state.installing.load(Ordering::SeqCst) {
        return Err("le dictionnaire est en cours d'installation".into());
    }
    dictionary::remove(&state.dictionary_path).map_err(|e| e.to_string())
}

// -- Assistant IA -----------------------------------------------------------

#[derive(Clone, Serialize)]
struct AiChunk<'a> {
    request: u32,
    text: &'a str,
}

/// Interroge l'assistant sur la scène en cours. Le texte de la réponse arrive par
/// l'événement `ai-chunk` ; la réponse complète est renvoyée à la fin.
#[tauri::command]
async fn ask_ai(
    app: AppHandle,
    state: State<'_, AppState>,
    request: u32,
    action: AiAction,
    scene_title: String,
    scene_text: String,
    selection: Option<String>,
) -> R<AiReply> {
    // On prépare le contexte avant tout appel réseau, pour ne pas garder le verrou.
    let context = state.with(|p| {
        let all = p.cards()?;
        let present = mentions::detect(&scene_text, &all);
        let cards = all
            .into_iter()
            .filter(|c| {
                present
                    .iter()
                    .any(|m| m.id == c.id && m.card_type == c.card_type)
            })
            .collect();
        Ok(Context {
            novel_title: p.manifest.title.clone(),
            scene_title,
            scene_text,
            selection,
            cards,
        })
    })?;

    let assistant = Assistant::from_settings(&state.settings().ai).map_err(|e| e.to_string())?;
    assistant
        .ask(&action, &context, |text| {
            let _ = app.emit("ai-chunk", AiChunk { request, text });
        })
        .await
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let settings = Settings::load(&settings_path).unwrap_or_else(|e| {
                log::warn!("réglages illisibles, valeurs par défaut : {e}");
                Settings::default()
            });
            let dictionary_path = app.path().app_data_dir()?.join("wiktionnaire.sqlite");
            let state = AppState {
                project: Mutex::new(None),
                settings: Mutex::new(settings),
                settings_path,
                grammalecte_server: Mutex::new(None),
                lexicon: Mutex::new(None),
                dictionary_path,
                installing: AtomicBool::new(false),
            };
            start_grammalecte(&state);
            app.manage(state);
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
            create_project,
            open_project,
            project_info,
            tree,
            add_chapter,
            rename_chapter,
            delete_chapter,
            move_chapter,
            add_scene,
            read_scene,
            write_scene,
            move_scene,
            delete_scene,
            set_timeline,
            create_snapshot,
            auto_snapshot,
            list_snapshots,
            read_snapshot,
            restore_snapshot,
            delete_snapshot,
            export_novel,
            read_settings,
            write_settings,
            probe_local_ai,
            probe_grammalecte,
            check_grammar,
            list_cards,
            create_card,
            read_card,
            write_card,
            delete_card,
            add_card_type,
            stats,
            novel_stats,
            fix_typography,
            mentions,
            ask_ai,
            synonyms,
            define,
            dictionary_status,
            install_dictionary,
            remove_dictionary,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de démarrer Skrivagner")
        .run(|app, event| {
            if let RunEvent::Exit = event
                && let Some(state) = app.try_state::<AppState>()
            {
                if let Ok(mut s) = state.grammalecte_server.lock() {
                    s.take();
                }
                // Arrête le processus Python des synonymes (s'il n'est plus utilisé ailleurs).
                if let Ok(mut l) = state.lexicon.lock() {
                    l.take();
                }
            }
        });
}
