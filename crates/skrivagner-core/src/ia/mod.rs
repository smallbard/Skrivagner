//! Assistant d'écriture.
//!
//! L'assistant ne réécrit jamais le roman à la place de l'auteur : il relit, signale,
//! questionne et propose. Il reçoit la scène en cours et les fiches des éléments qui y
//! apparaissent, pour pouvoir vérifier la cohérence avec ce que l'auteur a établi.
//!
//! Deux moteurs, au choix dans les réglages :
//! - [`claude`] : Claude, par l'API d'Anthropic ;
//! - [`local`] : un modèle servi sur le poste par une API compatible OpenAI
//!   (Unsloth Studio, vLLM, llama.cpp, Ollama, LM Studio…). Le texte ne quitte pas la machine.

pub mod claude;
pub mod local;

use serde::{Deserialize, Serialize};

use crate::erreur::{Erreur, Resultat};
use crate::projet::Fiche;
use crate::reglages::{FournisseurIa, ReglagesIa};

pub(crate) const CONSIGNES: &str = "\
Tu es l'assistant d'écriture de Skrivagner, un logiciel où un auteur écrit son roman en français.

Ton rôle est celui d'un premier lecteur attentif et d'un éditeur bienveillant, pas d'un co-auteur :
- Le texte appartient à l'auteur. Respecte sa voix, son style, ses choix de narration. \
Ne réécris pas de passages entiers sauf demande explicite ; quand tu proposes une formulation, \
propose-la comme une option, courte, et explique pourquoi.
- Appuie chaque remarque sur le texte : cite le passage concerné entre guillemets.
- Les fiches (personnages, lieux, etc.) décrivent ce que l'auteur a établi. Quand le texte \
les contredit, signale-le sans décider à sa place lequel des deux a raison.
- Écris en français, avec la typographie française (guillemets « », espaces insécables). \
Réponds en Markdown sobre : courts paragraphes ou listes, sans titres superflus.
- Va à l'essentiel : quelques remarques utiles valent mieux qu'une liste exhaustive.";

/// Ce que l'auteur demande à l'assistant.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Relecture : langue, style, rythme, répétitions.
    Relire,
    /// Cohérence de la scène avec les fiches.
    Coherence,
    /// Pistes pour la suite ou pour débloquer la scène.
    Suggerer,
    /// Question libre de l'auteur.
    Question { question: String },
}

impl Action {
    pub(crate) fn consigne(&self) -> String {
        match self {
            Action::Relire => "Relis ce texte comme le ferait un éditeur. Relève les fautes \
                d'orthographe et de grammaire, puis les points de style qui méritent attention \
                (répétitions, lourdeurs, rythme, clarté). Pour chaque point, cite le passage et \
                propose une piste."
                .into(),
            Action::Coherence => "Vérifie la cohérence de ce texte avec les fiches : \
                descriptions physiques, âges, caractères, relations, lieux, chronologie. \
                Signale chaque contradiction en citant le texte et la fiche. S'il n'y en a pas, \
                dis-le en une phrase."
                .into(),
            Action::Suggerer => "L'auteur cherche des idées pour la suite de cette scène. \
                Propose trois pistes distinctes, chacune en quelques phrases, cohérentes avec \
                les personnages et ce qui précède. N'écris pas la scène à sa place."
                .into(),
            Action::Question { question } => question.trim().to_string(),
        }
    }

    /// Les tâches d'analyse fine méritent plus de réflexion que les échanges rapides.
    pub(crate) fn analyse_fine(&self) -> bool {
        matches!(self, Action::Coherence | Action::Relire)
    }
}

/// Ce que l'assistant voit du roman.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Contexte {
    pub titre_roman: String,
    pub titre_scene: String,
    pub texte_scene: String,
    /// Passage sélectionné par l'auteur, s'il y en a un.
    #[serde(default)]
    pub selection: Option<String>,
    /// Fiches des éléments présents dans la scène.
    #[serde(default)]
    pub fiches: Vec<Fiche>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reponse {
    pub texte: String,
    /// Vrai si la demande a été refusée par les garde-fous du modèle.
    pub refus: bool,
    /// Modèle qui a répondu.
    pub modele: String,
}

/// Le moteur choisi dans les réglages.
pub enum Assistant {
    Claude(claude::Claude),
    Local(local::Local),
}

impl Assistant {
    pub fn depuis_reglages(reglages: &ReglagesIa) -> Resultat<Self> {
        Ok(match reglages.fournisseur {
            FournisseurIa::Claude => Assistant::Claude(claude::Claude::depuis_env()?),
            FournisseurIa::Local => Assistant::Local(local::Local::nouveau(&reglages.local)?),
        })
    }

    /// Envoie la demande et transmet le texte de la réponse au fur et à mesure.
    pub async fn demander(
        &self,
        action: &Action,
        contexte: &Contexte,
        sur_texte: impl FnMut(&str),
    ) -> Resultat<Reponse> {
        let consigne = action.consigne();
        if consigne.is_empty() {
            return Err(Erreur::Invalide("la question est vide".into()));
        }
        let message = construire_message(contexte, &consigne);
        match self {
            Assistant::Claude(c) => c.demander(action, message, sur_texte).await,
            Assistant::Local(l) => l.demander(message, sur_texte).await,
        }
    }
}

pub(crate) fn construire_message(contexte: &Contexte, consigne: &str) -> String {
    let mut m = String::new();
    m.push_str(&format!("<roman titre=\"{}\">\n", contexte.titre_roman));
    if !contexte.fiches.is_empty() {
        m.push_str("<fiches>\n");
        for f in &contexte.fiches {
            m.push_str(&format!(
                "<fiche categorie=\"{}\" nom=\"{}\">\n",
                f.type_fiche, f.meta.nom
            ));
            if !f.meta.alias.is_empty() {
                m.push_str(&format!("alias : {}\n", f.meta.alias.join(", ")));
            }
            for (cle, valeur) in &f.meta.champs {
                if !valeur.trim().is_empty() {
                    m.push_str(&format!("{cle} : {}\n", valeur.trim()));
                }
            }
            if !f.notes.trim().is_empty() {
                m.push_str(&format!("notes :\n{}\n", f.notes.trim()));
            }
            m.push_str("</fiche>\n");
        }
        m.push_str("</fiches>\n");
    }
    m.push_str(&format!(
        "<scene titre=\"{}\">\n{}\n</scene>\n",
        contexte.titre_scene,
        contexte.texte_scene.trim()
    ));
    if let Some(sel) = contexte
        .selection
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        m.push_str(&format!(
            "<selection>\n{}\n</selection>\nLa demande porte sur ce passage sélectionné.\n",
            sel.trim()
        ));
    }
    m.push_str("</roman>\n\n");
    m.push_str(consigne);
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projet::MetaFiche;

    #[test]
    fn message_contient_le_contexte() {
        let ctx = Contexte {
            titre_roman: "Les Misérables".into(),
            titre_scene: "Digne".into(),
            texte_scene: "Valjean entra.".into(),
            selection: Some("entra".into()),
            fiches: vec![Fiche {
                id: "jv".into(),
                type_fiche: "personnages".into(),
                meta: MetaFiche {
                    nom: "Jean Valjean".into(),
                    alias: vec!["Valjean".into()],
                    champs: [
                        ("âge".to_string(), "46 ans".to_string()),
                        ("vide".into(), " ".into()),
                    ]
                    .into(),
                },
                notes: "Ancien forçat.".into(),
            }],
        };
        let m = construire_message(&ctx, "Relis.");
        assert!(m.contains("âge : 46 ans"));
        assert!(!m.contains("vide :"));
        assert!(m.contains("<selection>\nentra\n</selection>"));
        assert!(m.ends_with("Relis."));
    }
}
