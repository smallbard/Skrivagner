use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error("erreur d'accès au fichier {chemin} : {source}")]
    Fichier {
        chemin: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("métadonnées invalides dans {chemin} : {message}")]
    Metadonnees { chemin: PathBuf, message: String },
    #[error("{0} introuvable")]
    Introuvable(String),
    #[error("{0}")]
    Invalide(String),
    #[error("ce dossier contient déjà un roman")]
    ProjetExistant,
    #[error("assistant IA : {0}")]
    Ia(String),
}

pub type Resultat<T> = Result<T, Erreur>;

pub(crate) trait AvecChemin<T> {
    fn chemin(self, chemin: &std::path::Path) -> Resultat<T>;
}

impl<T> AvecChemin<T> for std::io::Result<T> {
    fn chemin(self, chemin: &std::path::Path) -> Resultat<T> {
        self.map_err(|source| Erreur::Fichier {
            chemin: chemin.to_path_buf(),
            source,
        })
    }
}
