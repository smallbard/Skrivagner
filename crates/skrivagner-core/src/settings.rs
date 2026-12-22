//! Réglages de l'application, communs à tous les romans.
//! Enregistrés en JSON dans le dossier de configuration de l'utilisateur.

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::error::{Error, Result, WithPath};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub ai: AiSettings,
    pub grammalecte: GrammalecteSettings,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AiProvider {
    #[default]
    Claude,
    /// Modèle local, par une API compatible OpenAI.
    Local,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiSettings {
    pub provider: AiProvider,
    pub local: LocalSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LocalSettings {
    /// Adresse de l'API, en général terminée par `/v1`.
    pub url: String,
    /// Nom du modèle servi ; vide : le premier que le serveur annonce.
    pub model: String,
    /// Clé d'API, si le serveur en demande une.
    pub key: Option<String>,
    /// Variable d'environnement contenant la clé (utilisée si `key` est vide).
    pub key_env: Option<String>,
    /// Laisser le modèle réfléchir avant de répondre (Qwen : `enable_thinking`). Plus lent.
    pub thinking: bool,
    /// Délai maximal sans nouvelles du serveur, en secondes.
    pub timeout_seconds: u64,
}

impl Default for LocalSettings {
    fn default() -> Self {
        Self {
            // Unsloth Studio : `unsloth studio --api-only -H 127.0.0.1 -p 8888`
            url: "http://127.0.0.1:8888/v1".into(),
            model: String::new(),
            key: None,
            key_env: None,
            thinking: false,
            timeout_seconds: 600,
        }
    }
}

impl LocalSettings {
    pub fn effective_key(&self) -> Option<String> {
        let non_empty = |s: &String| !s.trim().is_empty();
        self.key
            .clone()
            .filter(non_empty)
            .or_else(|| {
                self.key_env
                    .as_deref()
                    .filter(|v| !v.trim().is_empty())
                    .and_then(|v| std::env::var(v.trim()).ok())
                    .filter(non_empty)
            })
            .map(|s| s.trim().to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GrammalecteSettings {
    pub enabled: bool,
    /// Adresse du serveur Grammalecte (`grammalecte-server.py`).
    pub url: String,
    /// Dossier d'installation de Grammalecte : s'il est renseigné, Skrivagner lance
    /// lui-même le serveur.
    pub folder: Option<String>,
}

impl Default for GrammalecteSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            url: "http://127.0.0.1:8080".into(),
            folder: None,
        }
    }
}

impl GrammalecteSettings {
    /// Port de l'adresse réglée (8080 par défaut).
    pub fn port(&self) -> u16 {
        self.url
            .trim()
            .trim_end_matches('/')
            .rsplit(':')
            .next()
            .and_then(|p| p.parse().ok())
            .unwrap_or(8080)
    }
}

impl Settings {
    /// Lit les réglages ; un fichier absent donne les valeurs par défaut.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| Error::Metadata {
                path: path.to_path_buf(),
                message: e.to_string(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_path(path),
        }
    }

    /// Enregistre les réglages, lisibles par le seul utilisateur (ils peuvent contenir une clé).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).with_path(d)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| Error::Invalid(e.to_string()))?;
        crate::project::write_atomic(path, &text)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
                .with_path(path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config/settings.json");
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
        let mut s = Settings::default();
        s.ai.provider = AiProvider::Local;
        s.ai.local.model = "unsloth/Qwen4-35B-A3B-GGUF".into();
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
        // Un fichier partiel garde les valeurs par défaut pour le reste.
        std::fs::write(&path, r#"{"ai":{"provider":"local"}}"#).unwrap();
        let partial = Settings::load(&path).unwrap();
        assert_eq!(partial.ai.provider, AiProvider::Local);
        assert_eq!(partial.ai.local.url, "http://127.0.0.1:8888/v1");
    }

    #[test]
    fn grammalecte_port() {
        let mut g = GrammalecteSettings::default();
        assert_eq!(g.port(), 8080);
        g.url = "http://localhost:8095/".into();
        assert_eq!(g.port(), 8095);
        g.url = "http://localhost".into();
        assert_eq!(g.port(), 8080);
    }

    #[test]
    fn key() {
        let mut l = LocalSettings {
            key: Some("  ".into()),
            key_env: Some("SKRIVAGNER_TEST_MISSING_KEY".into()),
            ..Default::default()
        };
        assert_eq!(l.effective_key(), None);
        l.key = Some("abc".into());
        assert_eq!(l.effective_key().as_deref(), Some("abc"));
    }
}
