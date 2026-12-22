//! Instantanés : copies datées du texte d'une scène, pour revenir en arrière.
//!
//! ```text
//! instantanes/<scene>/<horodatage>.md   en-tête YAML (nom, date, titre de la scène) + texte
//! ```

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::erreur::{AvecChemin, Erreur, Resultat};
use crate::frontmatter;
use crate::projet::{Projet, ecrire_atomique};
use crate::stats;

const DOSSIER: &str = "instantanes";
/// Un instantané automatique n'est pris que si le dernier date de plus de 30 minutes.
const INTERVALLE_AUTO_MINUTES: i64 = 30;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
struct MetaInstantane {
    nom: String,
    date: String,
    titre_scene: String,
    #[serde(default)]
    automatique: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct VueInstantane {
    pub id: String,
    pub nom: String,
    /// Date RFC 3339.
    pub date: String,
    pub automatique: bool,
    pub mots: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Instantane {
    pub vue: VueInstantane,
    pub texte: String,
}

impl Projet {
    fn dossier_instantanes(&self, scene: &str) -> Resultat<PathBuf> {
        // `lire_scene` vérifie que la scène existe et que l'identifiant est sûr.
        self.lire_scene(scene)?;
        Ok(self.racine().join(DOSSIER).join(scene))
    }

    /// Prend un instantané du texte actuel de la scène.
    pub fn creer_instantane(&self, scene: &str, nom: &str) -> Resultat<VueInstantane> {
        self.instantane(scene, nom, false)
    }

    /// Instantané automatique, pris seulement si le texte a changé depuis le dernier
    /// et que celui-ci date de plus de 30 minutes.
    pub fn instantane_automatique(&self, scene: &str) -> Resultat<Option<VueInstantane>> {
        let texte = self.lire_scene(scene)?.texte;
        if texte.trim().is_empty() {
            return Ok(None);
        }
        if let Some(dernier) = self.lister_instantanes(scene)?.into_iter().next() {
            let recent = DateTime::parse_from_rfc3339(&dernier.date)
                .map(|d| {
                    (Local::now() - d.with_timezone(&Local)).num_minutes() < INTERVALLE_AUTO_MINUTES
                })
                .unwrap_or(false);
            if recent || self.lire_instantane(scene, &dernier.id)?.texte == texte {
                return Ok(None);
            }
        }
        self.instantane(scene, "Sauvegarde automatique", true)
            .map(Some)
    }

    fn instantane(&self, scene: &str, nom: &str, automatique: bool) -> Resultat<VueInstantane> {
        let s = self.lire_scene(scene)?;
        let dossier = self.dossier_instantanes(scene)?;
        fs::create_dir_all(&dossier).chemin(&dossier)?;
        let maintenant = Local::now();
        let base = maintenant.format("%Y-%m-%d_%H-%M-%S").to_string();
        let mut id = base.clone();
        let mut n = 2;
        while dossier.join(format!("{id}.md")).exists() {
            id = format!("{base}_{n}");
            n += 1;
        }
        let meta = MetaInstantane {
            nom: if nom.trim().is_empty() {
                "Instantané".into()
            } else {
                nom.trim().into()
            },
            date: maintenant.to_rfc3339(),
            titre_scene: s.meta.titre,
            automatique,
        };
        let contenu = frontmatter::ecrire(&meta, &s.texte)?;
        ecrire_atomique(&dossier.join(format!("{id}.md")), &contenu)?;
        Ok(vue(id, &meta, &s.texte))
    }

    /// Les instantanés de la scène, du plus récent au plus ancien.
    pub fn lister_instantanes(&self, scene: &str) -> Resultat<Vec<VueInstantane>> {
        let dossier = self.dossier_instantanes(scene)?;
        let Ok(entrees) = fs::read_dir(&dossier) else {
            return Ok(Vec::new());
        };
        let mut vues = Vec::new();
        for e in entrees {
            let chemin = e.chemin(&dossier)?.path();
            let Some(id) = chemin
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|_| chemin.extension().is_some_and(|x| x == "md"))
            else {
                continue;
            };
            vues.push(self.lire_instantane(scene, id)?.vue);
        }
        vues.sort_by(|a, b| b.id.cmp(&a.id));
        Ok(vues)
    }

    pub fn lire_instantane(&self, scene: &str, id: &str) -> Resultat<Instantane> {
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_digit() || c == '-' || c == '_')
        {
            return Err(Erreur::Invalide(format!("instantané invalide : « {id} »")));
        }
        let chemin = self.dossier_instantanes(scene)?.join(format!("{id}.md"));
        let contenu = fs::read_to_string(&chemin).chemin(&chemin)?;
        let (meta, texte) = frontmatter::lire::<MetaInstantane>(&contenu, &chemin)?;
        Ok(Instantane {
            vue: vue(id.into(), &meta, &texte),
            texte,
        })
    }

    /// Remplace le texte de la scène par celui de l'instantané, après avoir pris
    /// un instantané du texte actuel : une restauration se défait toujours.
    pub fn restaurer_instantane(&self, scene: &str, id: &str) -> Resultat<()> {
        let ancien = self.lire_instantane(scene, id)?;
        self.creer_instantane(
            scene,
            &format!("Avant restauration de « {} »", ancien.vue.nom),
        )?;
        let mut s = self.lire_scene(scene)?;
        s.texte = ancien.texte;
        self.ecrire_scene(&s)
    }

    pub fn supprimer_instantane(&self, scene: &str, id: &str) -> Resultat<()> {
        self.lire_instantane(scene, id)?;
        let chemin = self.dossier_instantanes(scene)?.join(format!("{id}.md"));
        fs::remove_file(&chemin).chemin(&chemin)
    }
}

fn vue(id: String, meta: &MetaInstantane, texte: &str) -> VueInstantane {
    VueInstantane {
        id,
        nom: meta.nom.clone(),
        date: meta.date.clone(),
        automatique: meta.automatique,
        mots: stats::compter(texte).mots,
    }
}

#[cfg(test)]
mod tests {
    use crate::Projet;

    #[test]
    fn cycle_complet() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Projet::creer(dir.path(), "Roman", "").unwrap();
        let c = p.ajouter_chapitre("Un").unwrap();
        let id = p.ajouter_scene(&c, "Scène").unwrap();
        let mut s = p.lire_scene(&id).unwrap();

        // Scène vide : pas d'instantané automatique.
        assert!(p.instantane_automatique(&id).unwrap().is_none());

        s.texte = "Première version.".into();
        p.ecrire_scene(&s).unwrap();
        let v1 = p.creer_instantane(&id, "Premier jet").unwrap();
        assert_eq!(v1.mots, 2);
        // Texte inchangé : pas de nouvel instantané automatique.
        assert!(p.instantane_automatique(&id).unwrap().is_none());

        s.texte = "Seconde version, très différente.".into();
        p.ecrire_scene(&s).unwrap();
        p.restaurer_instantane(&id, &v1.id).unwrap();
        assert_eq!(p.lire_scene(&id).unwrap().texte, "Première version.\n");

        let liste = p.lister_instantanes(&id).unwrap();
        assert_eq!(liste.len(), 2);
        assert!(liste[0].nom.starts_with("Avant restauration"));
        assert_eq!(
            p.lire_instantane(&id, &liste[0].id).unwrap().texte,
            "Seconde version, très différente.\n"
        );

        p.supprimer_instantane(&id, &v1.id).unwrap();
        assert_eq!(p.lister_instantanes(&id).unwrap().len(), 1);
        assert!(p.lire_instantane(&id, "../x").is_err());
    }
}
