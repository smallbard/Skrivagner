//! Un roman est un dossier :
//!
//! ```text
//! MonRoman/
//!   skrivagner.yaml           manifeste : titre, auteur, plan (chapitres → scènes), types de fiches
//!   scenes/<scene>.md         une scène par fichier (en-tête YAML + texte Markdown)
//!   cards/<type>/<card>.md    une fiche par fichier (personnage, lieu…)
//!   trash/                    éléments supprimés, jamais effacés définitivement
//! ```
//!
//! L'ordre du récit est porté par le manifeste : déplacer une scène ne renomme aucun fichier.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result, WithPath};
use crate::frontmatter;
use crate::stats;

pub const MANIFEST_FILE: &str = "skrivagner.yaml";
const SCENES_DIR: &str = "scenes";
const CARDS_DIR: &str = "cards";
const TRASH_DIR: &str = "trash";
const FORMAT_VERSION: u32 = 2;
/// Préfixe d'un élément de chronologie qui désigne une fiche : `card:<catégorie>/<id>`.
const TIMELINE_CARD_PREFIX: &str = "card:";

// ---------------------------------------------------------------------------
// Manifeste
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    #[serde(default = "default_card_types")]
    pub card_types: Vec<CardType>,
    /// Ordre de l'histoire (chronologie interne), distinct de l'ordre de lecture.
    /// Chaque élément est un identifiant de scène, ou `card:<catégorie>/<id>` pour un
    /// événement décrit par une fiche.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timeline: Vec<String>,
    /// Objectif du roman, en mots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_goal: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub scenes: Vec<String>,
}

/// Une catégorie de fiches. Les types par défaut sont modifiables, et l'auteur peut en créer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CardType {
    /// Nom du sous-dossier de `cards/`.
    pub id: String,
    /// Libellé au pluriel, affiché dans l'interface.
    pub label: String,
    /// Champs proposés à la création d'une fiche.
    #[serde(default)]
    pub fields: Vec<String>,
}

fn card_type(id: &str, label: &str, fields: &[&str]) -> CardType {
    CardType {
        id: id.into(),
        label: label.into(),
        fields: fields.iter().map(|f| f.to_string()).collect(),
    }
}

pub fn default_card_types() -> Vec<CardType> {
    vec![
        card_type(
            "characters",
            "Personnages",
            &[
                "rôle",
                "âge",
                "apparence",
                "caractère",
                "motivation",
                "histoire",
            ],
        ),
        card_type("places", "Lieux", &["description", "ambiance", "histoire"]),
        card_type(
            "objects",
            "Objets",
            &["description", "propriétaire", "importance"],
        ),
        card_type(
            "organizations",
            "Organisations",
            &["description", "membres", "objectifs"],
        ),
        card_type(
            "events",
            "Événements",
            &["date", "description", "conséquences"],
        ),
        card_type("glossary", "Lexique", &["définition"]),
    ]
}

// ---------------------------------------------------------------------------
// Scènes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Draft,
    ToReview,
    Done,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SceneMeta {
    pub title: String,
    #[serde(default)]
    pub status: Status,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// Personnage dont on suit le point de vue (identifiant de fiche).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point_of_view: Option<String>,
    /// Moment de l'histoire, en texte libre (« printemps 1832 », « jour 3 »…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story_time: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub id: String,
    pub meta: SceneMeta,
    /// Texte en Markdown.
    pub text: String,
}

// ---------------------------------------------------------------------------
// Fiches
// ---------------------------------------------------------------------------

/// Métadonnées d'une fiche, telles que l'interface les reçoit et les renvoie :
/// `{ name, aliases, fields: { … } }`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CardMeta {
    pub name: String,
    /// Autres noms sous lesquels l'élément apparaît dans le texte (surnoms, titres…).
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Champs libres (rôle, âge, description…).
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
}

/// En-tête YAML d'une fiche sur disque : les champs libres y sont à plat, à côté du nom
/// (`rôle: …` plutôt que `fields: { rôle: … }`), pour rester lisibles à la main.
#[derive(Debug, Default, Serialize, Deserialize)]
struct CardHeader {
    #[serde(default)]
    name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<String>,
    /// Les valeurs YAML qui ne sont pas du texte sont converties à la lecture.
    #[serde(default, flatten, deserialize_with = "fields_as_text")]
    fields: BTreeMap<String, String>,
}

impl From<CardHeader> for CardMeta {
    fn from(h: CardHeader) -> Self {
        CardMeta {
            name: h.name,
            aliases: h.aliases,
            fields: h.fields,
        }
    }
}

impl From<&CardMeta> for CardHeader {
    fn from(m: &CardMeta) -> Self {
        CardHeader {
            name: m.name.clone(),
            aliases: m.aliases.clone(),
            fields: m.fields.clone(),
        }
    }
}

fn fields_as_text<'de, D>(d: D) -> std::result::Result<BTreeMap<String, String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: BTreeMap<String, serde_yaml_ng::Value> = BTreeMap::deserialize(d)?;
    Ok(raw
        .into_iter()
        .map(|(key, value)| {
            let text = match value {
                serde_yaml_ng::Value::Null => String::new(),
                serde_yaml_ng::Value::String(s) => s,
                serde_yaml_ng::Value::Bool(b) => b.to_string(),
                serde_yaml_ng::Value::Number(n) => n.to_string(),
                other => serde_yaml_ng::to_string(&other)
                    .unwrap_or_default()
                    .trim_end()
                    .to_string(),
            };
            (key, text)
        })
        .collect())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Card {
    pub id: String,
    pub card_type: String,
    pub meta: CardMeta,
    /// Notes libres en Markdown.
    pub notes: String,
}

// ---------------------------------------------------------------------------
// Vues pour l'interface
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct SceneView {
    pub id: String,
    pub title: String,
    pub status: Status,
    pub words: usize,
    pub summary: String,
    pub point_of_view: Option<String>,
    pub story_time: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChapterView {
    pub id: String,
    pub title: String,
    pub scenes: Vec<SceneView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CardView {
    pub id: String,
    pub card_type: String,
    pub name: String,
    pub aliases: Vec<String>,
}

// ---------------------------------------------------------------------------
// Projet
// ---------------------------------------------------------------------------

/// Seul le numéro de format est lu d'abord : un manifeste d'un autre format
/// n'a pas forcément les mêmes champs.
#[derive(Deserialize)]
struct FormatOnly {
    #[serde(default)]
    format: u32,
}

#[derive(Debug, Clone)]
pub struct Project {
    root: PathBuf,
    pub manifest: Manifest,
}

impl Project {
    pub fn create(folder: &Path, title: &str, author: &str) -> Result<Self> {
        if folder.join(MANIFEST_FILE).exists() {
            return Err(Error::ProjectExists);
        }
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("le titre du roman est vide".into()));
        }
        fs::create_dir_all(folder.join(SCENES_DIR)).with_path(folder)?;
        let manifest = Manifest {
            format: FORMAT_VERSION,
            title: title.into(),
            author: author.trim().into(),
            chapters: Vec::new(),
            card_types: default_card_types(),
            timeline: Vec::new(),
            word_goal: None,
        };
        for t in &manifest.card_types {
            let d = folder.join(CARDS_DIR).join(&t.id);
            fs::create_dir_all(&d).with_path(&d)?;
        }
        let project = Self {
            root: folder.to_path_buf(),
            manifest,
        };
        project.save_manifest()?;
        Ok(project)
    }

    pub fn open(folder: &Path) -> Result<Self> {
        let path = folder.join(MANIFEST_FILE);
        let text = fs::read_to_string(&path).with_path(&path)?;
        let metadata_error = |e: serde_yaml_ng::Error| Error::Metadata {
            path: path.clone(),
            message: e.to_string(),
        };
        let FormatOnly { format } = serde_yaml_ng::from_str(&text).map_err(metadata_error)?;
        if format != FORMAT_VERSION {
            return Err(Error::Invalid(format!(
                "format de roman non pris en charge (format {format}) : \
                 cette version de Skrivagner ouvre uniquement les romans au format {FORMAT_VERSION}"
            )));
        }
        let manifest: Manifest = serde_yaml_ng::from_str(&text).map_err(metadata_error)?;
        Ok(Self {
            root: folder.to_path_buf(),
            manifest,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn save_manifest(&self) -> Result<()> {
        let text =
            serde_yaml_ng::to_string(&self.manifest).map_err(|e| Error::Invalid(e.to_string()))?;
        write_atomic(&self.root.join(MANIFEST_FILE), &text)
    }

    // -- Plan du récit -------------------------------------------------------

    pub fn tree(&self) -> Result<Vec<ChapterView>> {
        self.manifest
            .chapters
            .iter()
            .map(|c| {
                let scenes = c
                    .scenes
                    .iter()
                    .map(|id| {
                        let s = self.read_scene(id)?;
                        Ok(SceneView {
                            words: stats::count(&s.text).words,
                            id: s.id,
                            title: s.meta.title,
                            status: s.meta.status,
                            summary: s.meta.summary,
                            point_of_view: s.meta.point_of_view,
                            story_time: s.meta.story_time,
                        })
                    })
                    .collect::<Result<_>>()?;
                Ok(ChapterView {
                    id: c.id.clone(),
                    title: c.title.clone(),
                    scenes,
                })
            })
            .collect()
    }

    pub fn add_chapter(&mut self, title: &str) -> Result<String> {
        let existing: HashSet<&str> = self
            .manifest
            .chapters
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        let id = unique_id(&format!("chapter-{title}"), |c| existing.contains(c));
        self.manifest.chapters.push(Chapter {
            id: id.clone(),
            title: title.trim().into(),
            scenes: Vec::new(),
        });
        self.save_manifest()?;
        Ok(id)
    }

    pub fn rename_chapter(&mut self, id: &str, title: &str) -> Result<()> {
        self.chapter_mut(id)?.title = title.trim().into();
        self.save_manifest()
    }

    /// Supprime un chapitre ; ses scènes sont envoyées à la corbeille.
    pub fn delete_chapter(&mut self, id: &str) -> Result<()> {
        let index = self
            .manifest
            .chapters
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| Error::NotFound(format!("chapitre « {id} »")))?;
        let chapter = self.manifest.chapters.remove(index);
        self.manifest
            .timeline
            .retain(|e| !chapter.scenes.contains(e));
        for scene in &chapter.scenes {
            self.move_to_trash(&self.scene_path(scene))?;
        }
        self.save_manifest()
    }

    pub fn move_chapter(&mut self, id: &str, index: usize) -> Result<()> {
        let from = self
            .manifest
            .chapters
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| Error::NotFound(format!("chapitre « {id} »")))?;
        let c = self.manifest.chapters.remove(from);
        let index = index.min(self.manifest.chapters.len());
        self.manifest.chapters.insert(index, c);
        self.save_manifest()
    }

    pub fn add_scene(&mut self, chapter: &str, title: &str) -> Result<String> {
        self.chapter_mut(chapter)?; // vérifie l'existence avant d'écrire quoi que ce soit
        let scenes_dir = self.root.join(SCENES_DIR);
        let id = unique_id(title, |c| scenes_dir.join(format!("{c}.md")).exists());
        let scene = Scene {
            id: id.clone(),
            meta: SceneMeta {
                title: title.trim().into(),
                ..Default::default()
            },
            text: String::new(),
        };
        self.write_scene(&scene)?;
        self.chapter_mut(chapter)?.scenes.push(id.clone());
        self.save_manifest()?;
        Ok(id)
    }

    pub fn read_scene(&self, id: &str) -> Result<Scene> {
        let path = self.scene_path(id);
        let content = fs::read_to_string(&path).with_path(&path)?;
        let (meta, text) = frontmatter::read::<SceneMeta>(&content, &path)?;
        Ok(Scene {
            id: id.into(),
            meta,
            text,
        })
    }

    pub fn write_scene(&self, scene: &Scene) -> Result<()> {
        validate_id(&scene.id)?;
        let content = frontmatter::write(&scene.meta, &scene.text)?;
        write_atomic(&self.scene_path(&scene.id), &content)
    }

    pub fn move_scene(&mut self, id: &str, to_chapter: &str, index: usize) -> Result<()> {
        self.chapter_mut(to_chapter)?;
        let mut found = false;
        for c in &mut self.manifest.chapters {
            if let Some(i) = c.scenes.iter().position(|s| s == id) {
                c.scenes.remove(i);
                found = true;
            }
        }
        if !found {
            return Err(Error::NotFound(format!("scène « {id} »")));
        }
        let target = self.chapter_mut(to_chapter)?;
        let index = index.min(target.scenes.len());
        target.scenes.insert(index, id.into());
        self.save_manifest()
    }

    pub fn delete_scene(&mut self, id: &str) -> Result<()> {
        for c in &mut self.manifest.chapters {
            c.scenes.retain(|s| s != id);
        }
        self.manifest.timeline.retain(|s| s != id);
        self.move_to_trash(&self.scene_path(id))?;
        self.save_manifest()
    }

    /// Toutes les scènes dans l'ordre de lecture.
    pub fn ordered_scenes(&self) -> Result<Vec<Scene>> {
        self.manifest
            .chapters
            .iter()
            .flat_map(|c| c.scenes.iter())
            .map(|id| self.read_scene(id))
            .collect()
    }

    /// Remplace l'ordre chronologique. Les éléments inconnus et les doublons sont ignorés.
    pub fn set_timeline(&mut self, items: Vec<String>) -> Result<()> {
        let scenes: HashSet<&str> = self
            .manifest
            .chapters
            .iter()
            .flat_map(|c| c.scenes.iter().map(String::as_str))
            .collect();
        let mut seen = HashSet::new();
        let mut timeline = Vec::new();
        for item in items {
            let valid = match item
                .strip_prefix(TIMELINE_CARD_PREFIX)
                .and_then(|r| r.split_once('/'))
            {
                Some((t, id)) => self.card_path(t, id).map(|p| p.exists()).unwrap_or(false),
                None => scenes.contains(item.as_str()),
            };
            if valid && seen.insert(item.clone()) {
                timeline.push(item);
            }
        }
        self.manifest.timeline = timeline;
        self.save_manifest()
    }

    // -- Fiches ---------------------------------------------------------------

    pub fn list_cards(&self) -> Result<Vec<CardView>> {
        let mut views = Vec::new();
        for t in &self.manifest.card_types {
            let folder = self.root.join(CARDS_DIR).join(&t.id);
            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries {
                let path = entry.with_path(&folder)?.path();
                if path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let card = self.read_card(&t.id, id)?;
                views.push(CardView {
                    id: card.id,
                    card_type: card.card_type,
                    name: card.meta.name,
                    aliases: card.meta.aliases,
                });
            }
        }
        views.sort_by(|a, b| {
            (a.card_type.as_str(), a.name.to_lowercase())
                .cmp(&(b.card_type.as_str(), b.name.to_lowercase()))
        });
        Ok(views)
    }

    /// Toutes les fiches, complètes.
    pub fn cards(&self) -> Result<Vec<Card>> {
        self.list_cards()?
            .into_iter()
            .map(|v| self.read_card(&v.card_type, &v.id))
            .collect()
    }

    pub fn create_card(&self, card_type: &str, name: &str) -> Result<Card> {
        let t = self.card_type(card_type)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("le nom de la fiche est vide".into()));
        }
        let folder = self.root.join(CARDS_DIR).join(&t.id);
        let id = unique_id(name, |c| folder.join(format!("{c}.md")).exists());
        let card = Card {
            id,
            card_type: t.id.clone(),
            meta: CardMeta {
                name: name.into(),
                aliases: Vec::new(),
                fields: t
                    .fields
                    .iter()
                    .map(|f| (f.clone(), String::new()))
                    .collect(),
            },
            notes: String::new(),
        };
        self.write_card(&card)?;
        Ok(card)
    }

    pub fn read_card(&self, card_type: &str, id: &str) -> Result<Card> {
        let path = self.card_path(card_type, id)?;
        let content = fs::read_to_string(&path).with_path(&path)?;
        let (header, notes) = frontmatter::read::<CardHeader>(&content, &path)?;
        let mut meta = CardMeta::from(header);
        if meta.name.is_empty() {
            meta.name = id.into();
        }
        Ok(Card {
            id: id.into(),
            card_type: card_type.into(),
            meta,
            notes,
        })
    }

    pub fn write_card(&self, card: &Card) -> Result<()> {
        let path = self.card_path(&card.card_type, &card.id)?;
        if let Some(d) = path.parent() {
            fs::create_dir_all(d).with_path(d)?;
        }
        let content = frontmatter::write(&CardHeader::from(&card.meta), &card.notes)?;
        write_atomic(&path, &content)
    }

    pub fn delete_card(&self, card_type: &str, id: &str) -> Result<()> {
        let path = self.card_path(card_type, id)?;
        self.move_to_trash(&path)
    }

    pub fn add_card_type(&mut self, label: &str, fields: Vec<String>) -> Result<CardType> {
        let label = label.trim();
        if label.is_empty() {
            return Err(Error::Invalid("le nom de la catégorie est vide".into()));
        }
        let existing: HashSet<String> = self
            .manifest
            .card_types
            .iter()
            .map(|t| t.id.clone())
            .collect();
        let id = unique_id(label, |c| existing.contains(c));
        let t = CardType {
            id,
            label: label.into(),
            fields,
        };
        let d = self.root.join(CARDS_DIR).join(&t.id);
        fs::create_dir_all(&d).with_path(&d)?;
        self.manifest.card_types.push(t.clone());
        self.save_manifest()?;
        Ok(t)
    }

    // -- Interne --------------------------------------------------------------

    fn chapter_mut(&mut self, id: &str) -> Result<&mut Chapter> {
        self.manifest
            .chapters
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| Error::NotFound(format!("chapitre « {id} »")))
    }

    fn card_type(&self, id: &str) -> Result<&CardType> {
        self.manifest
            .card_types
            .iter()
            .find(|t| t.id == id)
            .ok_or_else(|| Error::NotFound(format!("catégorie de fiches « {id} »")))
    }

    fn scene_path(&self, id: &str) -> PathBuf {
        self.root.join(SCENES_DIR).join(format!("{id}.md"))
    }

    fn card_path(&self, card_type: &str, id: &str) -> Result<PathBuf> {
        validate_id(card_type)?;
        validate_id(id)?;
        Ok(self
            .root
            .join(CARDS_DIR)
            .join(card_type)
            .join(format!("{id}.md")))
    }

    fn move_to_trash(&self, path: &Path) -> Result<()> {
        if !path.exists() {
            return Ok(());
        }
        let relative = path.strip_prefix(&self.root).unwrap_or(path);
        let mut target = self.root.join(TRASH_DIR).join(relative);
        if let Some(d) = target.parent() {
            fs::create_dir_all(d).with_path(d)?;
        }
        let mut n = 2;
        while target.exists() {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("item");
            target.set_file_name(format!("{stem}-{n}.md"));
            n += 1;
        }
        fs::rename(path, &target).with_path(path)
    }
}

/// Un identifiant sert de nom de fichier : il ne doit jamais permettre de sortir du dossier.
fn validate_id(id: &str) -> Result<()> {
    let valid = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if valid {
        Ok(())
    } else {
        Err(Error::Invalid(format!("identifiant invalide : « {id} »")))
    }
}

fn unique_id(base: &str, exists: impl Fn(&str) -> bool) -> String {
    let mut base = slug::slugify(base);
    if base.is_empty() {
        base = "untitled".into();
    }
    base.truncate(60);
    let base = base.trim_end_matches('-').to_string();
    if !exists(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|c| !exists(c))
        .expect("suite infinie")
}

/// Écrit dans un fichier temporaire puis le renomme : un plantage en cours d'écriture
/// ne peut pas laisser un texte à moitié enregistré.
pub(crate) fn write_atomic(path: &Path, content: &str) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, content).with_path(&tmp)?;
    fs::rename(&tmp, path).with_path(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> (tempfile::TempDir, Project) {
        let dir = tempfile::tempdir().unwrap();
        let p = Project::create(dir.path(), "Les Misérables", "Victor Hugo").unwrap();
        (dir, p)
    }

    /// Le JSON envoyé à l'interface garde les champs groupés dans `meta.fields`
    /// (sur disque, ils sont à plat dans l'en-tête YAML), et l'aller-retour est fidèle.
    #[test]
    fn card_as_json() {
        let (_dir, p) = project();
        let c = p.create_card("characters", "Cosette").unwrap();
        let json = serde_json::to_value(&c).unwrap();
        assert!(json["meta"]["fields"].is_object(), "{json}");
        assert_eq!(json["meta"]["fields"]["rôle"], "");
        let reread: Card = serde_json::from_value(json).unwrap();
        assert_eq!(reread, c);
    }

    #[test]
    fn create_and_reopen() {
        let (dir, mut p) = project();
        let ch = p.add_chapter("Un juste").unwrap();
        assert_eq!(ch, "chapter-un-juste");
        let sc = p.add_scene(&ch, "Monseigneur Bienvenu").unwrap();
        let mut scene = p.read_scene(&sc).unwrap();
        scene.text = "En 1815, M. Charles-François-Bienvenu Myriel était évêque de Digne.".into();
        p.write_scene(&scene).unwrap();

        let p2 = Project::open(dir.path()).unwrap();
        assert_eq!(p2.manifest.format, 2);
        assert_eq!(p2.manifest.title, "Les Misérables");
        let tree = p2.tree().unwrap();
        assert_eq!(tree[0].scenes[0].title, "Monseigneur Bienvenu");
        assert_eq!(tree[0].scenes[0].words, 11);
        assert!(dir.path().join("scenes/monseigneur-bienvenu.md").exists());
        assert!(dir.path().join("cards/characters").is_dir());
        assert!(Project::create(dir.path(), "x", "").is_err());
    }

    /// Un roman d'un autre format (ici l'ancien format 1, en français) est refusé
    /// avec un message clair, sans tenter de le lire.
    #[test]
    fn unsupported_format_rejected() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(MANIFEST_FILE),
            "format: 1\ntitre: Ancien roman\nchapitres: []\n",
        )
        .unwrap();
        let err = Project::open(dir.path()).unwrap_err().to_string();
        assert!(err.contains("format de roman non pris en charge"), "{err}");
        assert!(err.contains("format 1"), "{err}");
    }

    #[test]
    fn unique_ids() {
        let (_dir, mut p) = project();
        let ch = p.add_chapter("Un").unwrap();
        let a = p.add_scene(&ch, "Scène").unwrap();
        let b = p.add_scene(&ch, "Scène").unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("scene", "scene-2"));
    }

    #[test]
    fn move_between_chapters() {
        let (_dir, mut p) = project();
        let c1 = p.add_chapter("Un").unwrap();
        let c2 = p.add_chapter("Deux").unwrap();
        let s = p.add_scene(&c1, "A").unwrap();
        p.move_scene(&s, &c2, 0).unwrap();
        assert!(p.manifest.chapters[0].scenes.is_empty());
        assert_eq!(p.manifest.chapters[1].scenes, vec![s]);
    }

    #[test]
    fn delete_to_trash() {
        let (dir, mut p) = project();
        let c = p.add_chapter("Un").unwrap();
        let s = p.add_scene(&c, "A").unwrap();
        p.set_timeline(vec![s.clone()]).unwrap();
        p.delete_scene(&s).unwrap();
        assert!(p.manifest.timeline.is_empty());
        assert!(dir.path().join("trash/scenes/a.md").exists());
        assert!(p.manifest.chapters[0].scenes.is_empty());
    }

    #[test]
    fn timeline() {
        let (_dir, mut p) = project();
        let c = p.add_chapter("Un").unwrap();
        let a = p.add_scene(&c, "A").unwrap();
        let b = p.add_scene(&c, "B").unwrap();
        p.create_card("events", "La bataille").unwrap();
        p.set_timeline(vec![
            b.clone(),
            "card:events/la-bataille".into(),
            "inconnue".into(),
            a.clone(),
            b.clone(),
            "card:events/absente".into(),
        ])
        .unwrap();
        assert_eq!(
            p.manifest.timeline,
            vec![b, "card:events/la-bataille".into(), a]
        );
    }

    #[test]
    fn cards() {
        let (dir, p) = project();
        let mut c = p.create_card("characters", "Jean Valjean").unwrap();
        assert_eq!(c.id, "jean-valjean");
        c.meta.aliases = vec!["Monsieur Madeleine".into(), "Valjean".into()];
        c.meta.fields.insert("âge".into(), "46 ans".into());
        p.write_card(&c).unwrap();
        assert_eq!(p.read_card("characters", "jean-valjean").unwrap(), c);
        assert_eq!(p.list_cards().unwrap().len(), 1);

        // Une fiche écrite à la main, avec des valeurs non textuelles, reste lisible.
        fs::write(
            dir.path().join("cards/places/digne.md"),
            "---\nname: Digne\naltitude: 608\nquartiers: [haut, bas]\n---\nPréfecture.\n",
        )
        .unwrap();
        let d = p.read_card("places", "digne").unwrap();
        assert_eq!(d.meta.name, "Digne");
        assert_eq!(d.meta.fields["altitude"], "608");
        assert_eq!(d.notes, "Préfecture.\n");

        assert!(p.read_card("characters", "../../etc").is_err());
    }
}
