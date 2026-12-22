//! Lecture et écriture de fichiers Markdown avec un en-tête YAML :
//!
//! ```text
//! ---
//! titre: La rencontre
//! ---
//! Le texte de la scène…
//! ```

use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;

use crate::erreur::{Erreur, Resultat};

const DELIMITEUR: &str = "---";

/// Sépare l'en-tête YAML du corps. Sans en-tête, renvoie `("", texte)`.
pub fn separer(texte: &str) -> (&str, &str) {
    let texte = texte.strip_prefix('\u{feff}').unwrap_or(texte);
    let Some(reste) = texte
        .strip_prefix("---\r\n")
        .or_else(|| texte.strip_prefix("---\n"))
    else {
        return ("", texte);
    };
    // Cherche une ligne contenant uniquement `---`.
    let mut debut_ligne = 0;
    for ligne in reste.split_inclusive('\n') {
        if ligne.trim_end_matches(['\r', '\n']) == DELIMITEUR {
            let entete = &reste[..debut_ligne];
            let corps = &reste[debut_ligne + ligne.len()..];
            return (entete, corps);
        }
        debut_ligne += ligne.len();
    }
    // En-tête non refermé : on considère que tout est du corps.
    ("", texte)
}

pub fn lire<T: DeserializeOwned + Default>(texte: &str, chemin: &Path) -> Resultat<(T, String)> {
    let (entete, corps) = separer(texte);
    let meta = if entete.trim().is_empty() {
        T::default()
    } else {
        serde_yaml_ng::from_str(entete).map_err(|e| Erreur::Metadonnees {
            chemin: chemin.to_path_buf(),
            message: e.to_string(),
        })?
    };
    Ok((meta, corps.to_string()))
}

pub fn ecrire<T: Serialize>(meta: &T, corps: &str) -> Resultat<String> {
    let entete = serde_yaml_ng::to_string(meta).map_err(|e| Erreur::Invalide(e.to_string()))?;
    let mut sortie = String::with_capacity(entete.len() + corps.len() + 10);
    sortie.push_str("---\n");
    sortie.push_str(&entete);
    if !entete.ends_with('\n') {
        sortie.push('\n');
    }
    sortie.push_str("---\n");
    sortie.push_str(corps);
    if !corps.is_empty() && !corps.ends_with('\n') {
        sortie.push('\n');
    }
    Ok(sortie)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
    struct Meta {
        titre: String,
    }

    #[test]
    fn aller_retour() {
        let texte = ecrire(
            &Meta {
                titre: "Été".into(),
            },
            "Il pleuvait.\n\n---\n\nFin.",
        )
        .unwrap();
        let (meta, corps): (Meta, String) = lire(&texte, Path::new("x.md")).unwrap();
        assert_eq!(meta.titre, "Été");
        assert_eq!(corps, "Il pleuvait.\n\n---\n\nFin.\n");
    }

    #[test]
    fn sans_entete() {
        let (meta, corps): (Meta, String) = lire("Juste du texte", Path::new("x.md")).unwrap();
        assert_eq!(meta, Meta::default());
        assert_eq!(corps, "Juste du texte");
    }

    #[test]
    fn entete_non_referme() {
        assert_eq!(separer("---\ntitre: x\n"), ("", "---\ntitre: x\n"));
    }
}
