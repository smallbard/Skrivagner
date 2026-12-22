//! Cœur de Skrivagner : modèle d'un roman sur disque, typographie française,
//! statistiques, détection des mentions, assistant IA, synonymes et dictionnaire.
//!
//! Cette crate ne dépend pas de Tauri, ce qui permet de la tester seule.

pub mod ai;
pub mod dictionary;
pub mod error;
pub mod export;
pub mod frontmatter;
pub mod grammalecte;
pub mod lexicon;
pub mod mentions;
pub mod project;
pub mod settings;
pub mod snapshots;
pub mod stats;
pub mod typography;

pub use error::{Error, Result};
pub use project::Project;
