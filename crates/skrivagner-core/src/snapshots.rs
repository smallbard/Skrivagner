//! Instantanés : copies datées du texte d'une scène, pour revenir en arrière.
//!
//! ```text
//! snapshots/<scene>/<horodatage>.md   en-tête YAML (nom, date, titre de la scène) + texte
//! ```

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::error::{Error, Result, WithPath};
use crate::frontmatter;
use crate::project::{Project, write_atomic};
use crate::stats;

const FOLDER: &str = "snapshots";
/// Un instantané automatique n'est pris que si le dernier date de plus de 30 minutes.
const AUTO_INTERVAL_MINUTES: i64 = 30;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
struct SnapshotMeta {
    name: String,
    date: String,
    scene_title: String,
    #[serde(default)]
    automatic: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SnapshotView {
    pub id: String,
    pub name: String,
    /// Date RFC 3339.
    pub date: String,
    pub automatic: bool,
    pub words: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Snapshot {
    pub view: SnapshotView,
    pub text: String,
}

impl Project {
    fn snapshots_dir(&self, scene: &str) -> Result<PathBuf> {
        // `read_scene` vérifie que la scène existe et que l'identifiant est sûr.
        self.read_scene(scene)?;
        Ok(self.root().join(FOLDER).join(scene))
    }

    /// Prend un instantané du texte actuel de la scène.
    pub fn create_snapshot(&self, scene: &str, name: &str) -> Result<SnapshotView> {
        self.take_snapshot(scene, name, false)
    }

    /// Instantané automatique, pris seulement si le texte a changé depuis le dernier
    /// et que celui-ci date de plus de 30 minutes.
    pub fn auto_snapshot(&self, scene: &str) -> Result<Option<SnapshotView>> {
        let text = self.read_scene(scene)?.text;
        if text.trim().is_empty() {
            return Ok(None);
        }
        if let Some(last) = self.list_snapshots(scene)?.into_iter().next() {
            let recent = DateTime::parse_from_rfc3339(&last.date)
                .map(|d| {
                    (Local::now() - d.with_timezone(&Local)).num_minutes() < AUTO_INTERVAL_MINUTES
                })
                .unwrap_or(false);
            if recent || self.read_snapshot(scene, &last.id)?.text == text {
                return Ok(None);
            }
        }
        self.take_snapshot(scene, "Sauvegarde automatique", true)
            .map(Some)
    }

    fn take_snapshot(&self, scene: &str, name: &str, automatic: bool) -> Result<SnapshotView> {
        let s = self.read_scene(scene)?;
        let folder = self.snapshots_dir(scene)?;
        fs::create_dir_all(&folder).with_path(&folder)?;
        let now = Local::now();
        let base = now.format("%Y-%m-%d_%H-%M-%S").to_string();
        let mut id = base.clone();
        let mut n = 2;
        while folder.join(format!("{id}.md")).exists() {
            id = format!("{base}_{n}");
            n += 1;
        }
        let meta = SnapshotMeta {
            name: if name.trim().is_empty() {
                "Instantané".into()
            } else {
                name.trim().into()
            },
            date: now.to_rfc3339(),
            scene_title: s.meta.title,
            automatic,
        };
        let content = frontmatter::write(&meta, &s.text)?;
        write_atomic(&folder.join(format!("{id}.md")), &content)?;
        Ok(snapshot_view(id, &meta, &s.text))
    }

    /// Les instantanés de la scène, du plus récent au plus ancien.
    pub fn list_snapshots(&self, scene: &str) -> Result<Vec<SnapshotView>> {
        let folder = self.snapshots_dir(scene)?;
        let Ok(entries) = fs::read_dir(&folder) else {
            return Ok(Vec::new());
        };
        let mut views = Vec::new();
        for e in entries {
            let path = e.with_path(&folder)?.path();
            let Some(id) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|_| path.extension().is_some_and(|x| x == "md"))
            else {
                continue;
            };
            views.push(self.read_snapshot(scene, id)?.view);
        }
        views.sort_by(|a, b| b.id.cmp(&a.id));
        Ok(views)
    }

    pub fn read_snapshot(&self, scene: &str, id: &str) -> Result<Snapshot> {
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_digit() || c == '-' || c == '_')
        {
            return Err(Error::Invalid(format!("instantané invalide : « {id} »")));
        }
        let path = self.snapshots_dir(scene)?.join(format!("{id}.md"));
        let content = fs::read_to_string(&path).with_path(&path)?;
        let (meta, text) = frontmatter::read::<SnapshotMeta>(&content, &path)?;
        Ok(Snapshot {
            view: snapshot_view(id.into(), &meta, &text),
            text,
        })
    }

    /// Remplace le texte de la scène par celui de l'instantané, après avoir pris
    /// un instantané du texte actuel : une restauration se défait toujours.
    pub fn restore_snapshot(&self, scene: &str, id: &str) -> Result<()> {
        let old = self.read_snapshot(scene, id)?;
        self.create_snapshot(
            scene,
            &format!("Avant restauration de « {} »", old.view.name),
        )?;
        let mut s = self.read_scene(scene)?;
        s.text = old.text;
        self.write_scene(&s)
    }

    pub fn delete_snapshot(&self, scene: &str, id: &str) -> Result<()> {
        self.read_snapshot(scene, id)?;
        let path = self.snapshots_dir(scene)?.join(format!("{id}.md"));
        fs::remove_file(&path).with_path(&path)
    }
}

fn snapshot_view(id: String, meta: &SnapshotMeta, text: &str) -> SnapshotView {
    SnapshotView {
        id,
        name: meta.name.clone(),
        date: meta.date.clone(),
        automatic: meta.automatic,
        words: stats::count(text).words,
    }
}

#[cfg(test)]
mod tests {
    use crate::Project;

    #[test]
    fn full_cycle() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::create(dir.path(), "Roman", "").unwrap();
        let c = p.add_chapter("Un").unwrap();
        let id = p.add_scene(&c, "Scène").unwrap();
        let mut s = p.read_scene(&id).unwrap();

        // Scène vide : pas d'instantané automatique.
        assert!(p.auto_snapshot(&id).unwrap().is_none());

        s.text = "Première version.".into();
        p.write_scene(&s).unwrap();
        let v1 = p.create_snapshot(&id, "Premier jet").unwrap();
        assert_eq!(v1.words, 2);
        assert!(dir.path().join("snapshots").join(&id).is_dir());
        // Texte inchangé : pas de nouvel instantané automatique.
        assert!(p.auto_snapshot(&id).unwrap().is_none());

        s.text = "Seconde version, très différente.".into();
        p.write_scene(&s).unwrap();
        p.restore_snapshot(&id, &v1.id).unwrap();
        assert_eq!(p.read_scene(&id).unwrap().text, "Première version.\n");

        let list = p.list_snapshots(&id).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list[0].name.starts_with("Avant restauration"));
        assert_eq!(
            p.read_snapshot(&id, &list[0].id).unwrap().text,
            "Seconde version, très différente.\n"
        );

        p.delete_snapshot(&id, &v1.id).unwrap();
        assert_eq!(p.list_snapshots(&id).unwrap().len(), 1);
        assert!(p.read_snapshot(&id, "../x").is_err());
    }
}
