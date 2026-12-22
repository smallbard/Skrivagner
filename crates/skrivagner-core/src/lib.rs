//! Cœur de Skrivagner : modèle d'un roman sur disque, typographie française,
//! statistiques, détection des mentions et assistant IA.
//!
//! Cette crate ne dépend pas de Tauri, ce qui permet de la tester seule.

pub mod erreur;
pub mod export;
pub mod frontmatter;
pub mod grammalecte;
pub mod ia;
pub mod instantanes;
pub mod mentions;
pub mod projet;
pub mod reglages;
pub mod stats;
pub mod typographie;

pub use erreur::{Erreur, Resultat};
pub use projet::Projet;
