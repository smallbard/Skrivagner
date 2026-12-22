use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("erreur d'accès au fichier {path} : {source}")]
    File {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("métadonnées invalides dans {path} : {message}")]
    Metadata { path: PathBuf, message: String },
    #[error("{0} introuvable")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    #[error("ce dossier contient déjà un roman")]
    ProjectExists,
    #[error("assistant IA : {0}")]
    Ai(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) trait WithPath<T> {
    fn with_path(self, path: &std::path::Path) -> Result<T>;
}

impl<T> WithPath<T> for std::io::Result<T> {
    fn with_path(self, path: &std::path::Path) -> Result<T> {
        self.map_err(|source| Error::File {
            path: path.to_path_buf(),
            source,
        })
    }
}
