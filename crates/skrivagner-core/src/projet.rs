//! Un roman est un dossier :
//!
//! ```text
//! MonRoman/
//!   skrivagner.yaml            manifeste : titre, auteur, plan (chapitres → scènes), types de fiches
//!   recit/<scene>.md           une scène par fichier (en-tête YAML + texte Markdown)
//!   fiches/<type>/<fiche>.md   une fiche par fichier (personnage, lieu…)
//!   corbeille/                 éléments supprimés, jamais effacés définitivement
//! ```
//!
//! L'ordre du récit est porté par le manifeste : déplacer une scène ne renomme aucun fichier.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::erreur::{AvecChemin, Erreur, Resultat};
use crate::frontmatter;
use crate::stats;

pub const FICHIER_MANIFESTE: &str = "skrivagner.yaml";
const DOSSIER_RECIT: &str = "recit";
const DOSSIER_FICHES: &str = "fiches";
const DOSSIER_CORBEILLE: &str = "corbeille";
const VERSION_FORMAT: u32 = 1;

// ---------------------------------------------------------------------------
// Manifeste
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifeste {
    pub format: u32,
    pub titre: String,
    #[serde(default)]
    pub auteur: String,
    #[serde(default)]
    pub chapitres: Vec<Chapitre>,
    #[serde(default = "types_par_defaut")]
    pub types_fiches: Vec<TypeFiche>,
    /// Ordre de l'histoire (chronologie interne), distinct de l'ordre de lecture.
    /// Chaque élément est un identifiant de scène, ou `fiche:<catégorie>/<id>` pour un
    /// événement décrit par une fiche.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chronologie: Vec<String>,
    /// Objectif du roman, en mots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objectif_mots: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapitre {
    pub id: String,
    pub titre: String,
    #[serde(default)]
    pub scenes: Vec<String>,
}

/// Une catégorie de fiches. Les types par défaut sont modifiables, et l'auteur peut en créer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TypeFiche {
    /// Nom du sous-dossier de `fiches/`.
    pub id: String,
    /// Libellé au pluriel, affiché dans l'interface.
    pub libelle: String,
    /// Champs proposés à la création d'une fiche.
    #[serde(default)]
    pub champs: Vec<String>,
}

fn type_fiche(id: &str, libelle: &str, champs: &[&str]) -> TypeFiche {
    TypeFiche {
        id: id.into(),
        libelle: libelle.into(),
        champs: champs.iter().map(|c| c.to_string()).collect(),
    }
}

pub fn types_par_defaut() -> Vec<TypeFiche> {
    vec![
        type_fiche(
            "personnages",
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
        type_fiche("lieux", "Lieux", &["description", "ambiance", "histoire"]),
        type_fiche(
            "objets",
            "Objets",
            &["description", "propriétaire", "importance"],
        ),
        type_fiche(
            "organisations",
            "Organisations",
            &["description", "membres", "objectifs"],
        ),
        type_fiche(
            "evenements",
            "Événements",
            &["date", "description", "conséquences"],
        ),
        type_fiche("lexique", "Lexique", &["définition"]),
    ]
}

// ---------------------------------------------------------------------------
// Scènes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Statut {
    #[default]
    Brouillon,
    ARevoir,
    Termine,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MetaScene {
    pub titre: String,
    #[serde(default)]
    pub statut: Statut,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub resume: String,
    /// Personnage dont on suit le point de vue (identifiant de fiche).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point_de_vue: Option<String>,
    /// Moment de l'histoire, en texte libre (« printemps 1832 », « jour 3 »…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moment: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub id: String,
    pub meta: MetaScene,
    /// Texte en Markdown.
    pub texte: String,
}

// ---------------------------------------------------------------------------
// Fiches
// ---------------------------------------------------------------------------

/// Métadonnées d'une fiche, telles que l'interface les reçoit et les renvoie :
/// `{ nom, alias, champs: { … } }`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MetaFiche {
    pub nom: String,
    /// Autres noms sous lesquels l'élément apparaît dans le texte (surnoms, titres…).
    #[serde(default)]
    pub alias: Vec<String>,
    /// Champs libres (rôle, âge, description…).
    #[serde(default)]
    pub champs: BTreeMap<String, String>,
}

/// En-tête YAML d'une fiche sur disque : les champs libres y sont à plat, à côté du nom
/// (`rôle: …` plutôt que `champs: { rôle: … }`), pour rester lisibles à la main.
#[derive(Debug, Default, Serialize, Deserialize)]
struct EnteteFiche {
    #[serde(default)]
    nom: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    alias: Vec<String>,
    /// Les valeurs YAML qui ne sont pas du texte sont converties à la lecture.
    #[serde(default, flatten, deserialize_with = "champs_en_texte")]
    champs: BTreeMap<String, String>,
}

impl From<EnteteFiche> for MetaFiche {
    fn from(e: EnteteFiche) -> Self {
        MetaFiche {
            nom: e.nom,
            alias: e.alias,
            champs: e.champs,
        }
    }
}

impl From<&MetaFiche> for EnteteFiche {
    fn from(m: &MetaFiche) -> Self {
        EnteteFiche {
            nom: m.nom.clone(),
            alias: m.alias.clone(),
            champs: m.champs.clone(),
        }
    }
}

fn champs_en_texte<'de, D>(d: D) -> Result<BTreeMap<String, String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let brut: BTreeMap<String, serde_yaml_ng::Value> = BTreeMap::deserialize(d)?;
    Ok(brut
        .into_iter()
        .map(|(cle, valeur)| {
            let texte = match valeur {
                serde_yaml_ng::Value::Null => String::new(),
                serde_yaml_ng::Value::String(s) => s,
                serde_yaml_ng::Value::Bool(b) => b.to_string(),
                serde_yaml_ng::Value::Number(n) => n.to_string(),
                autre => serde_yaml_ng::to_string(&autre)
                    .unwrap_or_default()
                    .trim_end()
                    .to_string(),
            };
            (cle, texte)
        })
        .collect())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fiche {
    pub id: String,
    pub type_fiche: String,
    pub meta: MetaFiche,
    /// Notes libres en Markdown.
    pub notes: String,
}

// ---------------------------------------------------------------------------
// Vues pour l'interface
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct VueScene {
    pub id: String,
    pub titre: String,
    pub statut: Statut,
    pub mots: usize,
    pub resume: String,
    pub point_de_vue: Option<String>,
    pub moment: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VueChapitre {
    pub id: String,
    pub titre: String,
    pub scenes: Vec<VueScene>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VueFiche {
    pub id: String,
    pub type_fiche: String,
    pub nom: String,
    pub alias: Vec<String>,
}

// ---------------------------------------------------------------------------
// Projet
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Projet {
    racine: PathBuf,
    pub manifeste: Manifeste,
}

impl Projet {
    pub fn creer(dossier: &Path, titre: &str, auteur: &str) -> Resultat<Self> {
        if dossier.join(FICHIER_MANIFESTE).exists() {
            return Err(Erreur::ProjetExistant);
        }
        let titre = titre.trim();
        if titre.is_empty() {
            return Err(Erreur::Invalide("le titre du roman est vide".into()));
        }
        fs::create_dir_all(dossier.join(DOSSIER_RECIT)).chemin(dossier)?;
        let manifeste = Manifeste {
            format: VERSION_FORMAT,
            titre: titre.into(),
            auteur: auteur.trim().into(),
            chapitres: Vec::new(),
            types_fiches: types_par_defaut(),
            chronologie: Vec::new(),
            objectif_mots: None,
        };
        for t in &manifeste.types_fiches {
            let d = dossier.join(DOSSIER_FICHES).join(&t.id);
            fs::create_dir_all(&d).chemin(&d)?;
        }
        let projet = Self {
            racine: dossier.to_path_buf(),
            manifeste,
        };
        projet.enregistrer_manifeste()?;
        Ok(projet)
    }

    pub fn ouvrir(dossier: &Path) -> Resultat<Self> {
        let chemin = dossier.join(FICHIER_MANIFESTE);
        let texte = fs::read_to_string(&chemin).chemin(&chemin)?;
        let manifeste: Manifeste =
            serde_yaml_ng::from_str(&texte).map_err(|e| Erreur::Metadonnees {
                chemin: chemin.clone(),
                message: e.to_string(),
            })?;
        if manifeste.format > VERSION_FORMAT {
            return Err(Erreur::Invalide(format!(
                "ce roman a été créé avec une version plus récente de Skrivagner (format {})",
                manifeste.format
            )));
        }
        Ok(Self {
            racine: dossier.to_path_buf(),
            manifeste,
        })
    }

    pub fn racine(&self) -> &Path {
        &self.racine
    }

    pub fn enregistrer_manifeste(&self) -> Resultat<()> {
        let texte = serde_yaml_ng::to_string(&self.manifeste)
            .map_err(|e| Erreur::Invalide(e.to_string()))?;
        ecrire_atomique(&self.racine.join(FICHIER_MANIFESTE), &texte)
    }

    // -- Plan du récit -------------------------------------------------------

    pub fn arbre(&self) -> Resultat<Vec<VueChapitre>> {
        self.manifeste
            .chapitres
            .iter()
            .map(|c| {
                let scenes = c
                    .scenes
                    .iter()
                    .map(|id| {
                        let s = self.lire_scene(id)?;
                        Ok(VueScene {
                            mots: stats::compter(&s.texte).mots,
                            id: s.id,
                            titre: s.meta.titre,
                            statut: s.meta.statut,
                            resume: s.meta.resume,
                            point_de_vue: s.meta.point_de_vue,
                            moment: s.meta.moment,
                        })
                    })
                    .collect::<Resultat<_>>()?;
                Ok(VueChapitre {
                    id: c.id.clone(),
                    titre: c.titre.clone(),
                    scenes,
                })
            })
            .collect()
    }

    pub fn ajouter_chapitre(&mut self, titre: &str) -> Resultat<String> {
        let existants: HashSet<&str> = self
            .manifeste
            .chapitres
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        let id = identifiant_unique(&format!("chapitre-{titre}"), |c| existants.contains(c));
        self.manifeste.chapitres.push(Chapitre {
            id: id.clone(),
            titre: titre.trim().into(),
            scenes: Vec::new(),
        });
        self.enregistrer_manifeste()?;
        Ok(id)
    }

    pub fn renommer_chapitre(&mut self, id: &str, titre: &str) -> Resultat<()> {
        self.chapitre_mut(id)?.titre = titre.trim().into();
        self.enregistrer_manifeste()
    }

    /// Supprime un chapitre ; ses scènes sont envoyées à la corbeille.
    pub fn supprimer_chapitre(&mut self, id: &str) -> Resultat<()> {
        let index = self
            .manifeste
            .chapitres
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| Erreur::Introuvable(format!("chapitre « {id} »")))?;
        let chapitre = self.manifeste.chapitres.remove(index);
        self.manifeste
            .chronologie
            .retain(|e| !chapitre.scenes.contains(e));
        for scene in &chapitre.scenes {
            self.vers_corbeille(&self.chemin_scene(scene))?;
        }
        self.enregistrer_manifeste()
    }

    pub fn deplacer_chapitre(&mut self, id: &str, index: usize) -> Resultat<()> {
        let de = self
            .manifeste
            .chapitres
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| Erreur::Introuvable(format!("chapitre « {id} »")))?;
        let c = self.manifeste.chapitres.remove(de);
        let index = index.min(self.manifeste.chapitres.len());
        self.manifeste.chapitres.insert(index, c);
        self.enregistrer_manifeste()
    }

    pub fn ajouter_scene(&mut self, chapitre: &str, titre: &str) -> Resultat<String> {
        self.chapitre_mut(chapitre)?; // vérifie l'existence avant d'écrire quoi que ce soit
        let recit = self.racine.join(DOSSIER_RECIT);
        let id = identifiant_unique(titre, |c| recit.join(format!("{c}.md")).exists());
        let scene = Scene {
            id: id.clone(),
            meta: MetaScene {
                titre: titre.trim().into(),
                ..Default::default()
            },
            texte: String::new(),
        };
        self.ecrire_scene(&scene)?;
        self.chapitre_mut(chapitre)?.scenes.push(id.clone());
        self.enregistrer_manifeste()?;
        Ok(id)
    }

    pub fn lire_scene(&self, id: &str) -> Resultat<Scene> {
        let chemin = self.chemin_scene(id);
        let contenu = fs::read_to_string(&chemin).chemin(&chemin)?;
        let (meta, texte) = frontmatter::lire::<MetaScene>(&contenu, &chemin)?;
        Ok(Scene {
            id: id.into(),
            meta,
            texte,
        })
    }

    pub fn ecrire_scene(&self, scene: &Scene) -> Resultat<()> {
        verifier_identifiant(&scene.id)?;
        let contenu = frontmatter::ecrire(&scene.meta, &scene.texte)?;
        ecrire_atomique(&self.chemin_scene(&scene.id), &contenu)
    }

    pub fn deplacer_scene(&mut self, id: &str, vers_chapitre: &str, index: usize) -> Resultat<()> {
        self.chapitre_mut(vers_chapitre)?;
        let mut trouvee = false;
        for c in &mut self.manifeste.chapitres {
            if let Some(i) = c.scenes.iter().position(|s| s == id) {
                c.scenes.remove(i);
                trouvee = true;
            }
        }
        if !trouvee {
            return Err(Erreur::Introuvable(format!("scène « {id} »")));
        }
        let cible = self.chapitre_mut(vers_chapitre)?;
        let index = index.min(cible.scenes.len());
        cible.scenes.insert(index, id.into());
        self.enregistrer_manifeste()
    }

    pub fn supprimer_scene(&mut self, id: &str) -> Resultat<()> {
        for c in &mut self.manifeste.chapitres {
            c.scenes.retain(|s| s != id);
        }
        self.manifeste.chronologie.retain(|s| s != id);
        self.vers_corbeille(&self.chemin_scene(id))?;
        self.enregistrer_manifeste()
    }

    /// Toutes les scènes dans l'ordre de lecture.
    pub fn scenes_ordonnees(&self) -> Resultat<Vec<Scene>> {
        self.manifeste
            .chapitres
            .iter()
            .flat_map(|c| c.scenes.iter())
            .map(|id| self.lire_scene(id))
            .collect()
    }

    /// Remplace l'ordre chronologique. Les éléments inconnus et les doublons sont ignorés.
    pub fn definir_chronologie(&mut self, elements: Vec<String>) -> Resultat<()> {
        let scenes: HashSet<&str> = self
            .manifeste
            .chapitres
            .iter()
            .flat_map(|c| c.scenes.iter().map(String::as_str))
            .collect();
        let mut vus = HashSet::new();
        let mut chronologie = Vec::new();
        for e in elements {
            let valide = match e.strip_prefix("fiche:").and_then(|r| r.split_once('/')) {
                Some((t, id)) => self
                    .chemin_fiche(t, id)
                    .map(|c| c.exists())
                    .unwrap_or(false),
                None => scenes.contains(e.as_str()),
            };
            if valide && vus.insert(e.clone()) {
                chronologie.push(e);
            }
        }
        self.manifeste.chronologie = chronologie;
        self.enregistrer_manifeste()
    }

    // -- Fiches ---------------------------------------------------------------

    pub fn lister_fiches(&self) -> Resultat<Vec<VueFiche>> {
        let mut vues = Vec::new();
        for t in &self.manifeste.types_fiches {
            let dossier = self.racine.join(DOSSIER_FICHES).join(&t.id);
            let Ok(entrees) = fs::read_dir(&dossier) else {
                continue;
            };
            for entree in entrees {
                let chemin = entree.chemin(&dossier)?.path();
                if chemin.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                let Some(id) = chemin.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let fiche = self.lire_fiche(&t.id, id)?;
                vues.push(VueFiche {
                    id: fiche.id,
                    type_fiche: fiche.type_fiche,
                    nom: fiche.meta.nom,
                    alias: fiche.meta.alias,
                });
            }
        }
        vues.sort_by(|a, b| {
            (a.type_fiche.as_str(), a.nom.to_lowercase())
                .cmp(&(b.type_fiche.as_str(), b.nom.to_lowercase()))
        });
        Ok(vues)
    }

    /// Toutes les fiches, complètes.
    pub fn fiches(&self) -> Resultat<Vec<Fiche>> {
        self.lister_fiches()?
            .into_iter()
            .map(|v| self.lire_fiche(&v.type_fiche, &v.id))
            .collect()
    }

    pub fn creer_fiche(&self, type_fiche: &str, nom: &str) -> Resultat<Fiche> {
        let t = self.type_fiche(type_fiche)?;
        let nom = nom.trim();
        if nom.is_empty() {
            return Err(Erreur::Invalide("le nom de la fiche est vide".into()));
        }
        let dossier = self.racine.join(DOSSIER_FICHES).join(&t.id);
        let id = identifiant_unique(nom, |c| dossier.join(format!("{c}.md")).exists());
        let fiche = Fiche {
            id,
            type_fiche: t.id.clone(),
            meta: MetaFiche {
                nom: nom.into(),
                alias: Vec::new(),
                champs: t
                    .champs
                    .iter()
                    .map(|c| (c.clone(), String::new()))
                    .collect(),
            },
            notes: String::new(),
        };
        self.ecrire_fiche(&fiche)?;
        Ok(fiche)
    }

    pub fn lire_fiche(&self, type_fiche: &str, id: &str) -> Resultat<Fiche> {
        let chemin = self.chemin_fiche(type_fiche, id)?;
        let contenu = fs::read_to_string(&chemin).chemin(&chemin)?;
        let (entete, notes) = frontmatter::lire::<EnteteFiche>(&contenu, &chemin)?;
        let mut meta = MetaFiche::from(entete);
        if meta.nom.is_empty() {
            meta.nom = id.into();
        }
        Ok(Fiche {
            id: id.into(),
            type_fiche: type_fiche.into(),
            meta,
            notes,
        })
    }

    pub fn ecrire_fiche(&self, fiche: &Fiche) -> Resultat<()> {
        let chemin = self.chemin_fiche(&fiche.type_fiche, &fiche.id)?;
        if let Some(d) = chemin.parent() {
            fs::create_dir_all(d).chemin(d)?;
        }
        let contenu = frontmatter::ecrire(&EnteteFiche::from(&fiche.meta), &fiche.notes)?;
        ecrire_atomique(&chemin, &contenu)
    }

    pub fn supprimer_fiche(&self, type_fiche: &str, id: &str) -> Resultat<()> {
        let chemin = self.chemin_fiche(type_fiche, id)?;
        self.vers_corbeille(&chemin)
    }

    pub fn ajouter_type_fiche(
        &mut self,
        libelle: &str,
        champs: Vec<String>,
    ) -> Resultat<TypeFiche> {
        let libelle = libelle.trim();
        if libelle.is_empty() {
            return Err(Erreur::Invalide("le nom de la catégorie est vide".into()));
        }
        let existants: HashSet<String> = self
            .manifeste
            .types_fiches
            .iter()
            .map(|t| t.id.clone())
            .collect();
        let id = identifiant_unique(libelle, |c| existants.contains(c));
        let t = TypeFiche {
            id,
            libelle: libelle.into(),
            champs,
        };
        let d = self.racine.join(DOSSIER_FICHES).join(&t.id);
        fs::create_dir_all(&d).chemin(&d)?;
        self.manifeste.types_fiches.push(t.clone());
        self.enregistrer_manifeste()?;
        Ok(t)
    }

    // -- Interne --------------------------------------------------------------

    fn chapitre_mut(&mut self, id: &str) -> Resultat<&mut Chapitre> {
        self.manifeste
            .chapitres
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| Erreur::Introuvable(format!("chapitre « {id} »")))
    }

    fn type_fiche(&self, id: &str) -> Resultat<&TypeFiche> {
        self.manifeste
            .types_fiches
            .iter()
            .find(|t| t.id == id)
            .ok_or_else(|| Erreur::Introuvable(format!("catégorie de fiches « {id} »")))
    }

    fn chemin_scene(&self, id: &str) -> PathBuf {
        self.racine.join(DOSSIER_RECIT).join(format!("{id}.md"))
    }

    fn chemin_fiche(&self, type_fiche: &str, id: &str) -> Resultat<PathBuf> {
        verifier_identifiant(type_fiche)?;
        verifier_identifiant(id)?;
        Ok(self
            .racine
            .join(DOSSIER_FICHES)
            .join(type_fiche)
            .join(format!("{id}.md")))
    }

    fn vers_corbeille(&self, chemin: &Path) -> Resultat<()> {
        if !chemin.exists() {
            return Ok(());
        }
        let relatif = chemin.strip_prefix(&self.racine).unwrap_or(chemin);
        let mut cible = self.racine.join(DOSSIER_CORBEILLE).join(relatif);
        if let Some(d) = cible.parent() {
            fs::create_dir_all(d).chemin(d)?;
        }
        let mut n = 2;
        while cible.exists() {
            let stem = chemin
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("element");
            cible.set_file_name(format!("{stem}-{n}.md"));
            n += 1;
        }
        fs::rename(chemin, &cible).chemin(chemin)
    }
}

/// Un identifiant sert de nom de fichier : il ne doit jamais permettre de sortir du dossier.
fn verifier_identifiant(id: &str) -> Resultat<()> {
    let valide = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if valide {
        Ok(())
    } else {
        Err(Erreur::Invalide(format!("identifiant invalide : « {id} »")))
    }
}

fn identifiant_unique(base: &str, existe: impl Fn(&str) -> bool) -> String {
    let mut base = slug::slugify(base);
    if base.is_empty() {
        base = "sans-titre".into();
    }
    base.truncate(60);
    let base = base.trim_end_matches('-').to_string();
    if !existe(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|c| !existe(c))
        .expect("suite infinie")
}

/// Écrit dans un fichier temporaire puis le renomme : un plantage en cours d'écriture
/// ne peut pas laisser un texte à moitié enregistré.
pub(crate) fn ecrire_atomique(chemin: &Path, contenu: &str) -> Resultat<()> {
    let mut tmp = chemin.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, contenu).chemin(&tmp)?;
    fs::rename(&tmp, chemin).chemin(chemin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projet() -> (tempfile::TempDir, Projet) {
        let dir = tempfile::tempdir().unwrap();
        let p = Projet::creer(dir.path(), "Les Misérables", "Victor Hugo").unwrap();
        (dir, p)
    }

    /// Le JSON envoyé à l'interface garde les champs groupés dans `meta.champs`
    /// (sur disque, ils sont à plat dans l'en-tête YAML), et l'aller-retour est fidèle.
    #[test]
    fn fiche_en_json() {
        let (_dir, p) = projet();
        let f = p.creer_fiche("personnages", "Cosette").unwrap();
        let json = serde_json::to_value(&f).unwrap();
        assert!(json["meta"]["champs"].is_object(), "{json}");
        assert_eq!(json["meta"]["champs"]["rôle"], "");
        let relue: Fiche = serde_json::from_value(json).unwrap();
        assert_eq!(relue, f);
    }

    #[test]
    fn creation_et_reouverture() {
        let (dir, mut p) = projet();
        let ch = p.ajouter_chapitre("Un juste").unwrap();
        assert_eq!(ch, "chapitre-un-juste");
        let sc = p.ajouter_scene(&ch, "Monseigneur Bienvenu").unwrap();
        let mut scene = p.lire_scene(&sc).unwrap();
        scene.texte = "En 1815, M. Charles-François-Bienvenu Myriel était évêque de Digne.".into();
        p.ecrire_scene(&scene).unwrap();

        let p2 = Projet::ouvrir(dir.path()).unwrap();
        assert_eq!(p2.manifeste.titre, "Les Misérables");
        let arbre = p2.arbre().unwrap();
        assert_eq!(arbre[0].scenes[0].titre, "Monseigneur Bienvenu");
        assert_eq!(arbre[0].scenes[0].mots, 11);
        assert!(Projet::creer(dir.path(), "x", "").is_err());
    }

    #[test]
    fn identifiants_uniques() {
        let (_dir, mut p) = projet();
        let ch = p.ajouter_chapitre("Un").unwrap();
        let a = p.ajouter_scene(&ch, "Scène").unwrap();
        let b = p.ajouter_scene(&ch, "Scène").unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("scene", "scene-2"));
    }

    #[test]
    fn deplacement_entre_chapitres() {
        let (_dir, mut p) = projet();
        let c1 = p.ajouter_chapitre("Un").unwrap();
        let c2 = p.ajouter_chapitre("Deux").unwrap();
        let s = p.ajouter_scene(&c1, "A").unwrap();
        p.deplacer_scene(&s, &c2, 0).unwrap();
        assert!(p.manifeste.chapitres[0].scenes.is_empty());
        assert_eq!(p.manifeste.chapitres[1].scenes, vec![s]);
    }

    #[test]
    fn suppression_vers_corbeille() {
        let (dir, mut p) = projet();
        let c = p.ajouter_chapitre("Un").unwrap();
        let s = p.ajouter_scene(&c, "A").unwrap();
        p.definir_chronologie(vec![s.clone()]).unwrap();
        p.supprimer_scene(&s).unwrap();
        assert!(p.manifeste.chronologie.is_empty());
        assert!(dir.path().join("corbeille/recit/a.md").exists());
        assert!(p.manifeste.chapitres[0].scenes.is_empty());
    }

    #[test]
    fn chronologie() {
        let (_dir, mut p) = projet();
        let c = p.ajouter_chapitre("Un").unwrap();
        let a = p.ajouter_scene(&c, "A").unwrap();
        let b = p.ajouter_scene(&c, "B").unwrap();
        p.creer_fiche("evenements", "La bataille").unwrap();
        p.definir_chronologie(vec![
            b.clone(),
            "fiche:evenements/la-bataille".into(),
            "inconnue".into(),
            a.clone(),
            b.clone(),
            "fiche:evenements/absente".into(),
        ])
        .unwrap();
        assert_eq!(
            p.manifeste.chronologie,
            vec![b, "fiche:evenements/la-bataille".into(), a]
        );
    }

    #[test]
    fn fiches() {
        let (dir, p) = projet();
        let mut f = p.creer_fiche("personnages", "Jean Valjean").unwrap();
        assert_eq!(f.id, "jean-valjean");
        f.meta.alias = vec!["Monsieur Madeleine".into(), "Valjean".into()];
        f.meta.champs.insert("âge".into(), "46 ans".into());
        p.ecrire_fiche(&f).unwrap();
        assert_eq!(p.lire_fiche("personnages", "jean-valjean").unwrap(), f);
        assert_eq!(p.lister_fiches().unwrap().len(), 1);

        // Une fiche écrite à la main, avec des valeurs non textuelles, reste lisible.
        fs::write(
            dir.path().join("fiches/lieux/digne.md"),
            "---\nnom: Digne\naltitude: 608\nquartiers: [haut, bas]\n---\nPréfecture.\n",
        )
        .unwrap();
        let d = p.lire_fiche("lieux", "digne").unwrap();
        assert_eq!(d.meta.champs["altitude"], "608");
        assert_eq!(d.notes, "Préfecture.\n");

        assert!(p.lire_fiche("personnages", "../../etc").is_err());
    }
}
