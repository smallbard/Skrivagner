//! Dictionnaire hors ligne, tiré du Wiktionnaire (CC BY-SA et GFDL) par l'extraction
//! de kaikki.org (wiktextract).
//!
//! Le fichier source (un objet JSON par ligne, toutes langues confondues) est téléchargé
//! puis réduit aux entrées françaises, dans une base SQLite :
//! - `entries(key, word, data)` : `key` = mot en minuscules (apostrophe typographique),
//!   `data` = JSON compact de l'entrée réduite, compressé en deflate ;
//! - `meta(key, value)` : date d'installation, nombre d'entrées, adresse de la source.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use flate2::Compression;
use flate2::read::{DeflateDecoder, MultiGzDecoder};
use flate2::write::DeflateEncoder;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result, WithPath};

/// Extraction du Wiktionnaire français par kaikki.org, mise à jour chaque semaine.
pub const SOURCE_URL: &str = "https://kaikki.org/frwiktionary/raw-wiktextract-data.jsonl.gz";

/// Nombre de lignes par transaction pendant l'import.
const BATCH: usize = 10_000;
/// Au plus autant d'exemples gardés par sens.
const MAX_EXAMPLES: usize = 2;
/// Intervalle entre deux signalements de progression du téléchargement.
const DOWNLOAD_STEP: u64 = 1 << 20;

// -- Types exposés à l'interface ---------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DictionaryEntry {
    pub word: String,
    /// Pour l'entrée d'un lemme ajoutée à partir d'une forme fléchie : le mot demandé.
    pub lemma_of: Option<String>,
    /// Nature (« noun », « verb »…), telle que donnée par wiktextract.
    pub pos: String,
    /// Titre de la section, à afficher (« Nom commun », « Forme de verbe »…).
    pub pos_title: String,
    pub ipa: Option<String>,
    /// « masculin », « féminin » ou « masculin et féminin ».
    pub gender: Option<String>,
    pub etymology: Option<String>,
    pub senses: Vec<Sense>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sense {
    pub glosses: Vec<String>,
    /// Étiquettes en français (« Figuré », « Botanique », « Québec »…).
    pub tags: Vec<String>,
    pub examples: Vec<Example>,
    /// Lemmes dont ce sens est une forme fléchie.
    pub form_of: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Example {
    pub text: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DictionaryStatus {
    pub installed: bool,
    pub entries: u64,
    /// Date d'installation, RFC 3339 (UTC).
    pub installed_at: Option<String>,
    pub size_bytes: u64,
    pub source_url: String,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// `done` = octets reçus, `total` = taille annoncée.
    Download,
    /// `done` = octets compressés lus, `total` = taille du fichier compressé.
    Import,
}

/// Charge de l'événement de progression.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Progress {
    pub phase: Phase,
    pub done: u64,
    pub total: Option<u64>,
}

// -- Consultation ------------------------------------------------------------

pub struct Dictionary {
    db: Connection,
}

impl Dictionary {
    pub fn open(db: &Path) -> Result<Self> {
        if !db.is_file() {
            return Err(Error::Invalid(
                "le dictionnaire n'est pas installé : téléchargez-le dans les Réglages".into(),
            ));
        }
        let db = Connection::open_with_flags(
            db,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(sql)?;
        Ok(Self { db })
    }

    /// Entrées du mot (celles dont la casse correspond d'abord), puis celles des lemmes
    /// dont il est une forme fléchie (un seul niveau), marquées par `lemma_of`.
    pub fn lookup(&self, word: &str) -> Result<Vec<DictionaryEntry>> {
        let word = word.trim();
        if word.is_empty() {
            return Ok(Vec::new());
        }
        let wanted = normalize_apostrophes(word);
        let key = key(word);
        let mut entries = self.by_key(&key)?;
        // Tri stable : l'ordre du Wiktionnaire est gardé à casse égale.
        entries.sort_by_key(|e| e.word != wanted);

        let mut lemmas: Vec<String> = Vec::new();
        for lemma in entries
            .iter()
            .flat_map(|e| &e.senses)
            .flat_map(|s| &s.form_of)
        {
            if self::key(lemma) != key && !lemmas.contains(lemma) {
                lemmas.push(lemma.clone());
            }
        }
        for lemma in lemmas {
            let mut found = self.by_key(&self::key(&lemma))?;
            // « Allemands » renvoie à « Allemand », pas à « allemand ».
            if found.iter().any(|e| e.word == lemma) {
                found.retain(|e| e.word == lemma);
            }
            for mut e in found {
                e.lemma_of = Some(word.to_string());
                entries.push(e);
            }
        }
        Ok(entries)
    }

    fn by_key(&self, key: &str) -> Result<Vec<DictionaryEntry>> {
        let mut stmt = self
            .db
            .prepare_cached("SELECT word, data FROM entries WHERE key = ?1 ORDER BY rowid")
            .map_err(sql)?;
        let rows = stmt
            .query_map([key], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
            })
            .map_err(sql)?;
        let mut entries = Vec::new();
        for row in rows {
            let (word, data) = row.map_err(sql)?;
            entries.push(decode(word, &data)?);
        }
        Ok(entries)
    }
}

/// État de la base, sans erreur : une base absente ou illisible n'est pas installée.
pub fn status(db: &Path) -> DictionaryStatus {
    let mut s = DictionaryStatus {
        installed: false,
        entries: 0,
        installed_at: None,
        size_bytes: std::fs::metadata(db).map(|m| m.len()).unwrap_or(0),
        source_url: SOURCE_URL.to_string(),
    };
    let Ok(d) = Dictionary::open(db) else {
        return s;
    };
    let meta = |k: &str| -> Option<String> {
        d.db.query_row("SELECT value FROM meta WHERE key = ?1", [k], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    };
    let Some(entries) = meta("entries").and_then(|n| n.parse().ok()) else {
        return s;
    };
    s.installed = true;
    s.entries = entries;
    s.installed_at = meta("installed_at");
    if let Some(url) = meta("source_url") {
        s.source_url = url;
    }
    s
}

/// Supprime la base et ce qu'une installation interrompue aurait laissé.
pub fn remove(db: &Path) -> Result<()> {
    for path in [db.to_path_buf(), temp_db(db), temp_download(db)] {
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(e).with_path(&path);
            }
            _ => {}
        }
    }
    Ok(())
}

// -- Installation ------------------------------------------------------------

/// Télécharge le fichier de kaikki.org à côté de la base, l'importe dans une base
/// temporaire puis remplace l'ancienne d'un coup : celle-ci reste utilisable jusque-là.
pub async fn install(
    url: &str,
    dest_db: &Path,
    progress: impl Fn(Progress) + Send + Sync + 'static,
) -> Result<DictionaryStatus> {
    if let Some(parent) = dest_db.parent() {
        std::fs::create_dir_all(parent).with_path(parent)?;
    }
    let gz = temp_download(dest_db);
    let tmp = temp_db(dest_db);
    let progress = Arc::new(progress);
    let result = async {
        download(url, &gz, progress.as_ref()).await?;
        let (gz, tmp, dest, url) = (
            gz.clone(),
            tmp.clone(),
            dest_db.to_path_buf(),
            url.to_string(),
        );
        let progress = progress.clone();
        tokio::task::spawn_blocking(move || {
            import_gz(&gz, &tmp, &url, progress.as_ref())?;
            std::fs::rename(&tmp, &dest).with_path(&dest)
        })
        .await
        .map_err(|e| Error::Invalid(format!("dictionnaire : import interrompu ({e})")))?
    }
    .await;
    let _ = std::fs::remove_file(&gz);
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result?;
    Ok(status(dest_db))
}

async fn download(url: &str, dest: &Path, progress: &(impl Fn(Progress) + ?Sized)) -> Result<()> {
    use futures_util::StreamExt;

    let failed =
        |e: reqwest::Error| Error::Invalid(format!("téléchargement du dictionnaire : {e}"));
    let http = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(failed)?;
    let response = http
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failed)?;
    let total = response.content_length();
    let mut file = std::io::BufWriter::new(std::fs::File::create(dest).with_path(dest)?);
    let mut stream = response.bytes_stream();
    let (mut done, mut reported) = (0u64, 0u64);
    progress(Progress {
        phase: Phase::Download,
        done,
        total,
    });
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(failed)?;
        file.write_all(&chunk).with_path(dest)?;
        done += chunk.len() as u64;
        if done - reported >= DOWNLOAD_STEP {
            reported = done;
            progress(Progress {
                phase: Phase::Download,
                done,
                total,
            });
        }
    }
    file.flush().with_path(dest)?;
    progress(Progress {
        phase: Phase::Download,
        done,
        total,
    });
    Ok(())
}

/// Importe le fichier compressé ; la progression suit les octets compressés lus.
fn import_gz(
    gz: &Path,
    dest_db: &Path,
    url: &str,
    progress: &(impl Fn(Progress) + ?Sized),
) -> Result<u64> {
    let file = std::fs::File::open(gz).with_path(gz)?;
    let total = file.metadata().with_path(gz)?.len();
    let read = Arc::new(AtomicU64::new(0));
    let counting = Counting {
        inner: file,
        count: read.clone(),
    };
    let reader = BufReader::with_capacity(1 << 20, MultiGzDecoder::new(BufReader::new(counting)));
    let report = || {
        progress(Progress {
            phase: Phase::Import,
            done: read.load(Ordering::Relaxed),
            total: Some(total),
        })
    };
    let n = import_jsonl(reader, dest_db, |_| report())?;
    report();
    let db = Connection::open(dest_db).map_err(sql)?;
    db.execute(
        "INSERT OR REPLACE INTO meta(key, value) VALUES ('source_url', ?1)",
        [url],
    )
    .map_err(sql)?;
    Ok(n)
}

/// Compte les octets lus (pour suivre l'import d'un fichier compressé).
struct Counting<R> {
    inner: R,
    count: Arc<AtomicU64>,
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.count.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

/// Lit le JSONL de wiktextract et écrit les entrées françaises dans une nouvelle base
/// `dest_db` (remplacée si elle existe). Les lignes illisibles sont ignorées.
/// `progress` reçoit régulièrement le nombre de lignes lues. Renvoie le nombre d'entrées.
pub fn import_jsonl(
    mut reader: impl BufRead,
    dest_db: &Path,
    mut progress: impl FnMut(u64),
) -> Result<u64> {
    match std::fs::remove_file(dest_db) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e).with_path(dest_db),
        _ => {}
    }
    let mut db = Connection::open(dest_db).map_err(sql)?;
    db.execute_batch(
        "PRAGMA journal_mode = OFF;
         PRAGMA synchronous = OFF;
         CREATE TABLE entries(key TEXT NOT NULL, word TEXT NOT NULL, data BLOB NOT NULL);
         CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )
    .map_err(sql)?;

    let mut line = Vec::new();
    let (mut lines, mut entries) = (0u64, 0u64);
    let mut eof = false;
    while !eof {
        let tx = db.transaction().map_err(sql)?;
        {
            let mut insert = tx
                .prepare_cached("INSERT INTO entries(key, word, data) VALUES (?1, ?2, ?3)")
                .map_err(sql)?;
            for _ in 0..BATCH {
                line.clear();
                if reader
                    .read_until(b'\n', &mut line)
                    .map_err(|e| Error::Invalid(format!("lecture du dictionnaire : {e}")))?
                    == 0
                {
                    eof = true;
                    break;
                }
                lines += 1;
                let Some((word, data)) = reduce(&line) else {
                    continue;
                };
                insert
                    .execute(params![key(&word), word, data])
                    .map_err(sql)?;
                entries += 1;
            }
        }
        tx.commit().map_err(sql)?;
        progress(lines);
    }
    if entries == 0 {
        return Err(Error::Invalid(
            "le fichier ne contient aucune entrée française".into(),
        ));
    }
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    db.execute_batch("CREATE INDEX entries_key ON entries(key);")
        .map_err(sql)?;
    db.execute(
        "INSERT INTO meta(key, value) VALUES ('installed_at', ?1), ('entries', ?2), ('source_url', ?3)",
        params![now, entries.to_string(), SOURCE_URL],
    )
    .map_err(sql)?;
    Ok(entries)
}

// -- Réduction d'une entrée ----------------------------------------------------

#[derive(Deserialize)]
struct RawEntry {
    #[serde(default)]
    word: String,
    #[serde(default)]
    lang_code: String,
    #[serde(default)]
    pos: String,
    #[serde(default)]
    pos_title: String,
    #[serde(default)]
    etymology_texts: Vec<String>,
    #[serde(default)]
    senses: Vec<RawSense>,
    #[serde(default)]
    sounds: Vec<RawSound>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    raw_tags: Vec<String>,
}

#[derive(Deserialize)]
struct RawSense {
    #[serde(default)]
    glosses: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    raw_tags: Vec<String>,
    #[serde(default)]
    topics: Vec<String>,
    #[serde(default)]
    examples: Vec<RawExample>,
    #[serde(default)]
    form_of: Vec<RawForm>,
}

#[derive(Deserialize)]
struct RawExample {
    #[serde(default)]
    text: String,
    #[serde(default, rename = "ref")]
    reference: Option<String>,
}

#[derive(Deserialize)]
struct RawForm {
    #[serde(default)]
    word: String,
}

#[derive(Deserialize)]
struct RawSound {
    #[serde(default)]
    ipa: Option<String>,
}

/// Forme stockée, aux noms de champs courts (chaque entrée est compressée seule).
#[derive(Serialize, Deserialize)]
struct Stored {
    p: String,
    t: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    i: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    g: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    e: Option<String>,
    #[serde(default)]
    s: Vec<StoredSense>,
}

#[derive(Serialize, Deserialize)]
struct StoredSense {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    g: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    t: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    x: Vec<StoredExample>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    f: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct StoredExample {
    t: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    s: Option<String>,
}

/// Mot et données compressées d'une ligne, si c'est une entrée française lisible.
fn reduce(line: &[u8]) -> Option<(String, Vec<u8>)> {
    // Tri rapide avant l'analyse complète : la plupart des lignes sont d'autres langues.
    if !contains(line, br#""lang_code": "fr""#) && !contains(line, br#""lang_code":"fr""#) {
        return None;
    }
    let raw: RawEntry = serde_json::from_slice(line).ok()?;
    if raw.lang_code != "fr" || raw.word.trim().is_empty() {
        return None;
    }
    let senses: Vec<StoredSense> = raw
        .senses
        .into_iter()
        .filter(|s| s.glosses.iter().any(|g| !g.trim().is_empty()))
        .map(|s| {
            let mut tags: Vec<String> = Vec::new();
            let labels = s
                .tags
                .iter()
                .chain(&s.topics)
                .filter(|t| !matches!(t.as_str(), "form-of" | "alt-of" | "no-gloss"))
                .map(|t| label(t).map_or_else(|| t.clone(), str::to_string))
                .chain(s.raw_tags);
            for t in labels {
                if !t.trim().is_empty() && !tags.contains(&t) {
                    tags.push(t);
                }
            }
            StoredSense {
                g: s.glosses,
                t: tags,
                x: s.examples
                    .into_iter()
                    .filter(|x| !x.text.trim().is_empty())
                    .take(MAX_EXAMPLES)
                    .map(|x| StoredExample {
                        t: x.text,
                        s: x.reference.filter(|r| !r.trim().is_empty()),
                    })
                    .collect(),
                f: s.form_of
                    .into_iter()
                    .map(|f| f.word)
                    .filter(|w| !w.trim().is_empty())
                    .collect(),
            }
        })
        .collect();
    // Une forme fléchie reprend l'étymologie de la page, qui est celle d'un autre mot.
    let only_forms = !senses.is_empty() && senses.iter().all(|s| !s.f.is_empty());
    let stored = Stored {
        p: raw.pos,
        t: raw.pos_title,
        i: raw
            .sounds
            .into_iter()
            .filter_map(|s| s.ipa)
            .find(|i| !i.trim().is_empty()),
        g: gender(&raw.tags, &raw.raw_tags),
        e: raw
            .etymology_texts
            .into_iter()
            .find(|e| !e.trim().is_empty())
            .filter(|_| !only_forms),
        s: senses,
    };
    let json = serde_json::to_vec(&stored).ok()?;
    let mut z = DeflateEncoder::new(Vec::with_capacity(json.len() / 2), Compression::default());
    z.write_all(&json).ok()?;
    Some((raw.word, z.finish().ok()?))
}

fn decode(word: String, data: &[u8]) -> Result<DictionaryEntry> {
    let mut json = Vec::new();
    DeflateDecoder::new(data)
        .read_to_end(&mut json)
        .map_err(|e| Error::Invalid(format!("dictionnaire endommagé : {e}")))?;
    let s: Stored = serde_json::from_slice(&json)
        .map_err(|e| Error::Invalid(format!("dictionnaire endommagé : {e}")))?;
    Ok(DictionaryEntry {
        word,
        lemma_of: None,
        pos: s.p,
        pos_title: s.t,
        ipa: s.i,
        gender: s.g,
        etymology: s.e,
        senses: s
            .s
            .into_iter()
            .map(|s| Sense {
                glosses: s.g,
                tags: s.t,
                examples: s
                    .x
                    .into_iter()
                    .map(|x| Example {
                        text: x.t,
                        source: x.s,
                    })
                    .collect(),
                form_of: s.f,
            })
            .collect(),
    })
}

fn gender(tags: &[String], raw_tags: &[String]) -> Option<String> {
    let has = |t: &str| tags.iter().any(|x| x == t);
    let both = raw_tags
        .iter()
        .any(|r| r.starts_with("masculin et féminin"));
    match (has("masculine") || both, has("feminine") || both) {
        (true, true) => Some("masculin et féminin".into()),
        (true, false) => Some("masculin".into()),
        (false, true) => Some("féminin".into()),
        (false, false) => None,
    }
}

/// Clé de recherche : minuscules, apostrophe typographique (celle du Wiktionnaire).
fn key(word: &str) -> String {
    normalize_apostrophes(word.trim()).to_lowercase()
}

fn normalize_apostrophes(word: &str) -> String {
    word.replace('\'', "’")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn temp_db(db: &Path) -> PathBuf {
    with_suffix(db, ".tmp")
}

fn temp_download(db: &Path) -> PathBuf {
    with_suffix(db, ".download.gz")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

fn sql(e: rusqlite::Error) -> Error {
    Error::Invalid(format!("dictionnaire : {e}"))
}

/// Étiquettes de wiktextract (en anglais) rendues en français, comme sur le Wiktionnaire.
/// Les étiquettes inconnues sont gardées telles quelles.
fn label(tag: &str) -> Option<&'static str> {
    Some(match tag {
        // Registres, usages, figures
        "figuratively" => "Figuré",
        "broadly" => "Par extension",
        "familiar" => "Familier",
        "very-familiar" => "Très familier",
        "dated" => "Vieilli",
        "especially" => "En particulier",
        "specifically" => "Spécialement",
        "slang" => "Argot",
        "obsolete" => "Désuet",
        "archaic" => "Archaïque",
        "analogy" => "Par analogie",
        "metonymically" => "Par métonymie",
        "ellipsis" => "Par ellipse",
        "hyperbole" => "Par hyperbole",
        "euphemism" => "Par euphémisme",
        "litotes" => "Par litote",
        "pronominal" => "Pronominal",
        "reflexive" => "Réfléchi",
        "pejorative" => "Péjoratif",
        "rare" => "Rare",
        "plural" => "Au pluriel",
        "singular" => "Au singulier",
        "plural-only" => "Au pluriel uniquement",
        "Anglicism" => "Anglicisme",
        "physical" => "Au sens propre",
        "colloquial" => "Populaire",
        "informal" => "Familier",
        "intransitive" => "Intransitif",
        "transitive" => "Transitif",
        "indirect" => "Indirect",
        "impersonal" => "Impersonnel",
        "auxiliary" => "Auxiliaire",
        "vulgar" => "Vulgaire",
        "uncountable" => "Indénombrable",
        "countable" => "Dénombrable",
        "literary" => "Littéraire",
        "poetic" => "Poétique",
        "neologism" => "Néologisme",
        "ironic" => "Ironique",
        "offensive" => "Injurieux",
        "literally" => "Littéralement",
        "formal" => "Soutenu",
        "polite" => "Poli",
        "childish" => "Enfantin",
        "collective" | "collectively" => "Collectif",
        "generically" | "generally" => "Généralement",
        "idiomatic" => "Figé",
        "proverb" => "Proverbe",
        "abbreviation" => "Abréviation",
        "toponymic" => "Toponyme",
        "rhetoric" => "Rhétorique",
        "common" => "Courant",
        "partitive" => "Partitif",
        "Ancient" => "Antiquité",
        "Ancient-Roman" => "Antiquité romaine",
        "Middle-Ages" => "Moyen Âge",
        "Biblical" => "Bible",
        "Judaism" => "Judaïsme",
        "Hinduism" => "Hindouisme",
        "Nazism" => "Nazisme",
        "European-Union" => "Union européenne",
        // Domaines
        "botany" => "Botanique",
        "geography" => "Géographie",
        "music" => "Musique",
        "linguistic" => "Linguistique",
        "religion" => "Religion",
        "cuisine" | "cooking" => "Cuisine",
        "law" => "Droit",
        "medicine" => "Médecine",
        "heraldry" => "Héraldique",
        "military" => "Militaire",
        "nautical" => "Marine",
        "chemistry" => "Chimie",
        "computing" => "Informatique",
        "mathematics" => "Mathématiques",
        "history" => "Histoire",
        "metrology" => "Métrologie",
        "architecture" => "Architecture",
        "anatomy" => "Anatomie",
        "zoology" => "Zoologie",
        "technical" => "Technique",
        "sports" => "Sport",
        "politics" => "Politique",
        "grammar" => "Grammaire",
        "agriculture" => "Agriculture",
        "art" => "Art",
        "education" => "Éducation",
        "mechanical" => "Mécanique",
        "geology" => "Géologie",
        "biology" => "Biologie",
        "ornithology" => "Ornithologie",
        "philosophy" => "Philosophie",
        "typography" => "Typographie",
        "clothing" => "Habillement",
        "hunting" => "Chasse",
        "astronomy" => "Astronomie",
        "construction" => "Construction",
        "textiles" => "Textile",
        "commerce" => "Commerce",
        "electricity" => "Électricité",
        "cartography" => "Cartographie",
        "colorimetry" => "Colorimétrie",
        "psychology" => "Psychologie",
        "geometry" => "Géométrie",
        "finance" => "Finance",
        "forestry" => "Sylviculture",
        "sexuality" => "Sexualité",
        "entomology" => "Entomologie",
        "mineralogy" => "Minéralogie",
        "games" => "Jeux",
        "metallurgy" => "Métallurgie",
        "theater" => "Théâtre",
        "technology" => "Technologie",
        "programming" => "Programmation",
        "ichthyology" => "Ichtyologie",
        "automobile" => "Automobile",
        "numismatics" => "Numismatique",
        "literature" => "Littérature",
        "oenology" => "Œnologie",
        "Christianity" => "Christianisme",
        "carpentry" => "Menuiserie",
        "equestrianism" => "Équitation",
        "mammalogy" => "Mammalogie",
        "fishing" => "Pêche",
        "furniture" => "Mobilier",
        "ecology" => "Écologie",
        "railways" => "Chemin de fer",
        "Catholicism" => "Catholicisme",
        "masonry" => "Maçonnerie",
        "transport" => "Transport",
        "meteorology" => "Météorologie",
        "dance" => "Danse",
        "anthropology" => "Anthropologie",
        "film" => "Cinéma",
        "sociology" => "Sociologie",
        "telecommunications" => "Télécommunications",
        "jewelry" => "Joaillerie",
        "sewing" => "Couture",
        "mycology" => "Mycologie",
        "logic" => "Logique",
        "nobility" => "Noblesse",
        "aeronautics" => "Aéronautique",
        "journalism" => "Journalisme",
        "beverages" => "Boissons",
        "chess" => "Échecs",
        "hairdressing" => "Coiffure",
        "soccer" => "Football",
        "biogeography" => "Biogéographie",
        "astrology" => "Astrologie",
        "cycling" => "Cyclisme",
        "science" => "Sciences",
        "mythology" => "Mythologie",
        "algebra" => "Algèbre",
        "police" => "Police",
        "falconry" => "Fauconnerie",
        "surgery" => "Chirurgie",
        "psychiatry" => "Psychiatrie",
        "fencing" => "Escrime",
        "school" => "Scolaire",
        "topology" => "Topologie",
        "physiology" => "Physiologie",
        "hydrology" => "Hydrologie",
        "statistics" => "Statistiques",
        "astronautics" => "Astronautique",
        "photography" => "Photographie",
        "poetry" => "Poésie",
        "accounting" => "Comptabilité",
        "billiards" => "Billard",
        "editing" => "Édition",
        "biochemistry" => "Biochimie",
        "malacology" => "Malacologie",
        "horticulture" => "Horticulture",
        "weaving" => "Tissage",
        "petrography" => "Pétrographie",
        "physics" => "Physique",
        "economics" => "Économie",
        "painting" => "Peinture",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Échantillon réel : début du fichier de kaikki.org (dernière ligne tronquée).
    /// `SKRIVAGNER_WIKTIONARY_SAMPLE=…/debut.jsonl cargo test -p skrivagner-core dictionary`
    fn sample() -> Option<PathBuf> {
        let path = std::env::var_os("SKRIVAGNER_WIKTIONARY_SAMPLE").map(PathBuf::from)?;
        path.is_file().then_some(path)
    }

    /// Lignes réduites à l'essentiel, tirées de l'échantillon réel.
    const LINES: &str = r#"{"word": "chat", "lang_code": "fr", "lang": "Français", "pos": "noun", "pos_title": "Nom commun 1", "etymology_texts": ["Du latin cattus."], "senses": [{"glosses": ["Mammifère carnivore félin de taille moyenne."], "raw_tags": ["Félinologie"], "examples": [{"text": "Des chats regardaient.", "ref": "Théophile Gautier, Voyage en Espagne, 1859"}, {"text": "Un chat."}, {"text": "Un troisième."}]}, {"glosses": ["Personne rusée."], "tags": ["figuratively", "familiar"]}], "sounds": [{"ipa": "\\ʃa\\"}], "tags": ["masculine"]}
{"word": "chat", "lang_code": "en", "pos": "verb", "pos_title": "Verbe", "senses": [{"glosses": ["Bavarder."]}]}
{"word": "chats", "lang_code": "fr", "pos": "noun", "pos_title": "Forme de nom commun", "etymology_texts": ["Du latin cattus."], "senses": [{"glosses": ["Pluriel de chat."], "tags": ["form-of"], "form_of": [{"word": "chat"}]}], "sounds": [{"ipa": "\\ʃa\\"}], "tags": ["form-of", "masculine", "plural"]}
{"word": "Chats", "lang_code": "fr", "pos": "name", "pos_title": "Nom propre", "senses": [{"glosses": ["Lieu imaginaire."]}]}
{"word": "aujourd’hui", "lang_code": "fr", "pos": "adv", "pos_title": "Adverbe", "senses": [{"glosses": ["Au jour où l’on est."], "topics": ["botany"]}], "tags": ["masculine", "feminine"]}
{"word": "tronqu"#;

    fn import(text: &str) -> (tempfile::TempDir, PathBuf, u64) {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("wiktionnaire.sqlite");
        let mut calls = 0;
        let n = import_jsonl(text.as_bytes(), &db, |_| calls += 1).unwrap();
        assert!(calls > 0);
        (dir, db, n)
    }

    #[test]
    fn import_and_lookup() {
        let (_dir, db, n) = import(LINES);
        // L'entrée anglaise et la ligne tronquée sont écartées.
        assert_eq!(n, 4);
        let s = status(&db);
        assert!(s.installed);
        assert_eq!(s.entries, 4);
        assert!(s.installed_at.is_some());
        assert!(s.size_bytes > 0);
        assert_eq!(s.source_url, SOURCE_URL);

        let d = Dictionary::open(&db).unwrap();
        let chat = d.lookup("Chat").unwrap();
        assert_eq!(chat.len(), 1);
        let e = &chat[0];
        assert_eq!(e.word, "chat");
        assert_eq!(e.pos_title, "Nom commun 1");
        assert_eq!(e.ipa.as_deref(), Some("\\ʃa\\"));
        assert_eq!(e.gender.as_deref(), Some("masculin"));
        assert_eq!(e.etymology.as_deref(), Some("Du latin cattus."));
        assert_eq!(e.senses[0].tags, ["Félinologie"]);
        assert_eq!(e.senses[0].examples.len(), 2);
        assert_eq!(
            e.senses[0].examples[0].source.as_deref(),
            Some("Théophile Gautier, Voyage en Espagne, 1859")
        );
        assert_eq!(e.senses[0].examples[1].source, None);
        assert_eq!(e.senses[1].tags, ["Figuré", "Familier"]);

        // Apostrophe droite et genre double.
        let a = d.lookup("Aujourd'hui").unwrap();
        assert_eq!(a[0].gender.as_deref(), Some("masculin et féminin"));
        assert_eq!(a[0].senses[0].tags, ["Botanique"]);
        assert!(d.lookup("inconnu").unwrap().is_empty());
    }

    #[test]
    fn inflected_form() {
        let (_dir, db, _) = import(LINES);
        let d = Dictionary::open(&db).unwrap();
        let r = d.lookup("chats").unwrap();
        let words: Vec<_> = r
            .iter()
            .map(|e| (e.word.as_str(), e.lemma_of.as_deref()))
            .collect();
        // La casse demandée d'abord, puis le lemme.
        assert_eq!(
            words,
            [("chats", None), ("Chats", None), ("chat", Some("chats"))]
        );
        assert_eq!(r[0].senses[0].form_of, ["chat"]);
        // Étymologie d'une forme fléchie : celle de la page, donc écartée.
        assert_eq!(r[0].etymology, None);
        let r = d.lookup("Chats").unwrap();
        assert_eq!(r[0].word, "Chats");
    }

    #[test]
    fn not_installed() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("wiktionnaire.sqlite");
        assert!(!status(&db).installed);
        assert!(Dictionary::open(&db).is_err());
        assert!(import_jsonl("{\"word\": \"x\"}\n".as_bytes(), &db, |_| {}).is_err());
        remove(&db).unwrap();
    }

    /// Lignes réelles et complètes de kaikki.org (Wiktionnaire, CC BY-SA), dans l'ordre du
    /// fichier, dont des entrées d'autres langues ; la dernière ligne est tronquée.
    const EXTRACT: &str = include_str!("../testdata/wiktionnaire-extrait.jsonl");

    #[test]
    fn real_extract() {
        let (_dir, db, n) = import(EXTRACT);
        // drache ×3, dracher, Allemand, Allemands ×2, allemand ×2 ; ni picard, ni ancien
        // français, ni ligne tronquée.
        assert_eq!(n, 9);
        let d = Dictionary::open(&db).unwrap();

        let r = d.lookup("drache").unwrap();
        let titles: Vec<_> = r
            .iter()
            .map(|e| (e.word.as_str(), e.pos_title.as_str(), e.lemma_of.as_deref()))
            .collect();
        assert_eq!(
            titles,
            [
                ("drache", "Nom commun 1", None),
                ("drache", "Nom commun 2", None),
                ("drache", "Forme de verbe", None),
                ("dracher", "Verbe", Some("drache")),
            ]
        );
        assert_eq!(r[0].gender.as_deref(), Some("féminin"));
        assert!(
            r[0].ipa.as_deref().is_some_and(|i| i.contains("dʁaʃ")),
            "{:?}",
            r[0].ipa
        );
        assert!(r[0].etymology.is_some());
        assert_eq!(r[2].senses[0].form_of, ["dracher"]);
        assert_eq!(r[2].etymology, None);
        assert!(
            r[3].senses[0].tags.iter().any(|t| t == "Belgique"),
            "{:?}",
            r[3].senses[0].tags
        );

        // La forme renvoie à « Allemand », pas aux entrées « allemand » de même clé.
        let r = d.lookup("Allemands").unwrap();
        let words: Vec<_> = r
            .iter()
            .map(|e| (e.word.as_str(), e.lemma_of.is_some()))
            .collect();
        assert_eq!(
            words,
            [
                ("Allemands", false),
                ("Allemands", false),
                ("Allemand", true)
            ]
        );
        // En minuscules, la casse exacte passe d'abord.
        let r = d.lookup("allemand").unwrap();
        assert_eq!(
            r.iter().map(|e| e.word.as_str()).collect::<Vec<_>>(),
            ["allemand", "allemand", "Allemand"]
        );
    }

    /// Second temps de l'installation : import du fichier compressé téléchargé.
    #[test]
    fn import_compressed() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("wiktionnaire.sqlite");
        let gz = temp_download(&db);
        let mut z = flate2::write::GzEncoder::new(Vec::new(), Compression::default());
        z.write_all(LINES.as_bytes()).unwrap();
        std::fs::write(&gz, z.finish().unwrap()).unwrap();
        let size = std::fs::metadata(&gz).unwrap().len();
        let events = std::sync::Mutex::new(Vec::new());
        let n = import_gz(&gz, &db, "https://exemple.test/x.gz", &|p| {
            events.lock().unwrap().push(p)
        })
        .unwrap();
        assert_eq!(n, 4);
        let events = events.into_inner().unwrap();
        assert_eq!(
            events.last(),
            Some(&Progress {
                phase: Phase::Import,
                done: size,
                total: Some(size),
            })
        );
        assert_eq!(status(&db).source_url, "https://exemple.test/x.gz");
        remove(&db).unwrap();
        assert!(!db.exists() && !gz.exists());
    }

    /// Import de l'échantillon réel (52 142 lignes, 16 771 entrées françaises), si présent.
    #[test]
    fn real_sample() {
        let Some(path) = sample() else {
            eprintln!("SKRIVAGNER_WIKTIONARY_SAMPLE absent : test passé");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("wiktionnaire.sqlite");
        let file = BufReader::new(std::fs::File::open(&path).unwrap());
        let start = std::time::Instant::now();
        let n = import_jsonl(file, &db, |_| {}).unwrap();
        let size = std::fs::metadata(&db).unwrap().len();
        eprintln!(
            "{n} entrées, {size} octets ({} octets par entrée), {:?}",
            size / n,
            start.elapsed()
        );
        assert_eq!(n, 16_771);
        let d = Dictionary::open(&db).unwrap();
        let r = d.lookup("drache").unwrap();
        assert!(
            r.iter()
                .any(|e| e.word == "dracher" && e.lemma_of.as_deref() == Some("drache"))
        );
        let maison = d.lookup("maison").unwrap();
        assert!(
            maison
                .iter()
                .any(|e| e.pos_title == "Nom commun" && e.gender.as_deref() == Some("féminin"))
        );
        eprintln!(
            "{}",
            serde_json::to_string_pretty(&d.lookup("encyclopédie").unwrap()).unwrap()
        );
    }

    /// Installation complète réelle (≈ 720 Mo à télécharger) :
    /// `cargo test -p skrivagner-core install_real -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn install_real() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("wiktionnaire.sqlite");
        let s = install(SOURCE_URL, &db, |p| {
            if p.done % (50 << 20) < (1 << 20) {
                eprintln!("{p:?}");
            }
        })
        .await
        .unwrap();
        eprintln!("{s:?}");
        assert!(s.installed);
        assert!(s.entries > 300_000);
        let d = Dictionary::open(&db).unwrap();
        assert!(
            d.lookup("mangeait")
                .unwrap()
                .iter()
                .any(|e| e.word == "manger")
        );
        assert!(!temp_download(&db).exists());
    }
}
