//! Réglages de l'application, communs à tous les romans.
//! Enregistrés en JSON dans le dossier de configuration de l'utilisateur.

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::erreur::{AvecChemin, Erreur, Resultat};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Reglages {
    pub ia: ReglagesIa,
    pub grammalecte: ReglagesGrammalecte,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FournisseurIa {
    #[default]
    Claude,
    /// Modèle local, par une API compatible OpenAI.
    Local,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ReglagesIa {
    pub fournisseur: FournisseurIa,
    pub local: ReglagesLocal,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ReglagesLocal {
    /// Adresse de l'API, en général terminée par `/v1`.
    pub url: String,
    /// Nom du modèle servi ; vide : le premier que le serveur annonce.
    pub modele: String,
    /// Clé d'API, si le serveur en demande une.
    pub cle: Option<String>,
    /// Variable d'environnement contenant la clé (utilisée si `cle` est vide).
    pub cle_env: Option<String>,
    /// Laisser le modèle réfléchir avant de répondre (Qwen : `enable_thinking`). Plus lent.
    pub reflexion: bool,
    /// Délai maximal sans nouvelles du serveur, en secondes.
    pub delai_secondes: u64,
}

impl Default for ReglagesLocal {
    fn default() -> Self {
        Self {
            // Unsloth Studio : `unsloth studio --api-only -H 127.0.0.1 -p 8888`
            url: "http://127.0.0.1:8888/v1".into(),
            modele: String::new(),
            cle: None,
            cle_env: None,
            reflexion: false,
            delai_secondes: 600,
        }
    }
}

impl ReglagesLocal {
    pub fn cle_effective(&self) -> Option<String> {
        let non_vide = |s: &String| !s.trim().is_empty();
        self.cle
            .clone()
            .filter(non_vide)
            .or_else(|| {
                self.cle_env
                    .as_deref()
                    .filter(|v| !v.trim().is_empty())
                    .and_then(|v| std::env::var(v.trim()).ok())
                    .filter(non_vide)
            })
            .map(|s| s.trim().to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ReglagesGrammalecte {
    pub actif: bool,
    /// Adresse du serveur Grammalecte (`grammalecte-server.py`).
    pub url: String,
    /// Dossier d'installation de Grammalecte : s'il est renseigné, Skrivagner lance
    /// lui-même le serveur.
    pub dossier: Option<String>,
}

impl Default for ReglagesGrammalecte {
    fn default() -> Self {
        Self {
            actif: false,
            url: "http://127.0.0.1:8080".into(),
            dossier: None,
        }
    }
}

impl ReglagesGrammalecte {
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

impl Reglages {
    /// Lit les réglages ; un fichier absent donne les valeurs par défaut.
    pub fn charger(chemin: &Path) -> Resultat<Self> {
        match std::fs::read_to_string(chemin) {
            Ok(texte) => serde_json::from_str(&texte).map_err(|e| Erreur::Metadonnees {
                chemin: chemin.to_path_buf(),
                message: e.to_string(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).chemin(chemin),
        }
    }

    /// Enregistre les réglages, lisibles par le seul utilisateur (ils peuvent contenir une clé).
    pub fn enregistrer(&self, chemin: &Path) -> Resultat<()> {
        if let Some(d) = chemin.parent() {
            std::fs::create_dir_all(d).chemin(d)?;
        }
        let texte =
            serde_json::to_string_pretty(self).map_err(|e| Erreur::Invalide(e.to_string()))?;
        crate::projet::ecrire_atomique(chemin, &texte)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(chemin, std::fs::Permissions::from_mode(0o600))
                .chemin(chemin)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        let dir = tempfile::tempdir().unwrap();
        let chemin = dir.path().join("config/reglages.json");
        assert_eq!(Reglages::charger(&chemin).unwrap(), Reglages::default());
        let mut r = Reglages::default();
        r.ia.fournisseur = FournisseurIa::Local;
        r.ia.local.modele = "unsloth/Qwen4-35B-A3B-GGUF".into();
        r.enregistrer(&chemin).unwrap();
        assert_eq!(Reglages::charger(&chemin).unwrap(), r);
        // Un fichier partiel garde les valeurs par défaut pour le reste.
        std::fs::write(&chemin, r#"{"ia":{"fournisseur":"local"}}"#).unwrap();
        assert_eq!(
            Reglages::charger(&chemin).unwrap().ia.local.url,
            "http://127.0.0.1:8888/v1"
        );
    }

    #[test]
    fn port_grammalecte() {
        let mut g = ReglagesGrammalecte::default();
        assert_eq!(g.port(), 8080);
        g.url = "http://localhost:8095/".into();
        assert_eq!(g.port(), 8095);
        g.url = "http://localhost".into();
        assert_eq!(g.port(), 8080);
    }

    #[test]
    fn cle() {
        let mut l = ReglagesLocal {
            cle: Some("  ".into()),
            cle_env: Some("SKRIVAGNER_TEST_CLE_ABSENTE".into()),
            ..Default::default()
        };
        assert_eq!(l.cle_effective(), None);
        l.cle = Some("abc".into());
        assert_eq!(l.cle_effective().as_deref(), Some("abc"));
    }
}
