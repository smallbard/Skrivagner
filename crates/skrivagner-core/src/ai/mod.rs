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

use crate::error::{Error, Result};
use crate::project::Card;
use crate::settings::{AiProvider, AiSettings};

pub(crate) const INSTRUCTIONS: &str = "\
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
pub enum AiAction {
    /// Relecture : langue, style, rythme, répétitions.
    Review,
    /// Cohérence de la scène avec les fiches.
    Consistency,
    /// Pistes pour la suite ou pour débloquer la scène.
    Suggest,
    /// Question libre de l'auteur.
    Question { question: String },
}

impl AiAction {
    pub(crate) fn prompt(&self) -> String {
        match self {
            AiAction::Review => "Relis ce texte comme le ferait un éditeur. Relève les fautes \
                d'orthographe et de grammaire, puis les points de style qui méritent attention \
                (répétitions, lourdeurs, rythme, clarté). Pour chaque point, cite le passage et \
                propose une piste."
                .into(),
            AiAction::Consistency => "Vérifie la cohérence de ce texte avec les fiches : \
                descriptions physiques, âges, caractères, relations, lieux, chronologie. \
                Signale chaque contradiction en citant le texte et la fiche. S'il n'y en a pas, \
                dis-le en une phrase."
                .into(),
            AiAction::Suggest => "L'auteur cherche des idées pour la suite de cette scène. \
                Propose trois pistes distinctes, chacune en quelques phrases, cohérentes avec \
                les personnages et ce qui précède. N'écris pas la scène à sa place."
                .into(),
            AiAction::Question { question } => question.trim().to_string(),
        }
    }

    /// Les tâches d'analyse fine méritent plus de réflexion que les échanges rapides.
    pub(crate) fn needs_deep_analysis(&self) -> bool {
        matches!(self, AiAction::Consistency | AiAction::Review)
    }
}

/// Ce que l'assistant voit du roman.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Context {
    pub novel_title: String,
    pub scene_title: String,
    pub scene_text: String,
    /// Passage sélectionné par l'auteur, s'il y en a un.
    #[serde(default)]
    pub selection: Option<String>,
    /// Fiches des éléments présents dans la scène.
    #[serde(default)]
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiReply {
    pub text: String,
    /// Vrai si la demande a été refusée par les garde-fous du modèle.
    pub refused: bool,
    /// Modèle qui a répondu.
    pub model: String,
}

/// Le moteur choisi dans les réglages.
pub enum Assistant {
    Claude(claude::Claude),
    Local(local::Local),
}

impl Assistant {
    pub fn from_settings(settings: &AiSettings) -> Result<Self> {
        Ok(match settings.provider {
            AiProvider::Claude => Assistant::Claude(claude::Claude::from_env()?),
            AiProvider::Local => Assistant::Local(local::Local::new(&settings.local)?),
        })
    }

    /// Envoie la demande et transmet le texte de la réponse au fur et à mesure.
    pub async fn ask(
        &self,
        action: &AiAction,
        context: &Context,
        on_text: impl FnMut(&str),
    ) -> Result<AiReply> {
        let prompt = action.prompt();
        if prompt.is_empty() {
            return Err(Error::Invalid("la question est vide".into()));
        }
        let message = build_message(context, &prompt);
        match self {
            Assistant::Claude(c) => c.ask(action, message, on_text).await,
            Assistant::Local(l) => l.ask(message, on_text).await,
        }
    }
}

pub(crate) fn build_message(context: &Context, prompt: &str) -> String {
    let mut m = String::new();
    m.push_str(&format!("<roman titre=\"{}\">\n", context.novel_title));
    if !context.cards.is_empty() {
        m.push_str("<fiches>\n");
        for c in &context.cards {
            m.push_str(&format!(
                "<fiche categorie=\"{}\" nom=\"{}\">\n",
                c.card_type, c.meta.name
            ));
            if !c.meta.aliases.is_empty() {
                m.push_str(&format!("alias : {}\n", c.meta.aliases.join(", ")));
            }
            for (key, value) in &c.meta.fields {
                if !value.trim().is_empty() {
                    m.push_str(&format!("{key} : {}\n", value.trim()));
                }
            }
            if !c.notes.trim().is_empty() {
                m.push_str(&format!("notes :\n{}\n", c.notes.trim()));
            }
            m.push_str("</fiche>\n");
        }
        m.push_str("</fiches>\n");
    }
    m.push_str(&format!(
        "<scene titre=\"{}\">\n{}\n</scene>\n",
        context.scene_title,
        context.scene_text.trim()
    ));
    if let Some(sel) = context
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
    m.push_str(prompt);
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::CardMeta;

    #[test]
    fn message_contains_context() {
        let ctx = Context {
            novel_title: "Les Misérables".into(),
            scene_title: "Digne".into(),
            scene_text: "Valjean entra.".into(),
            selection: Some("entra".into()),
            cards: vec![Card {
                id: "jv".into(),
                card_type: "characters".into(),
                meta: CardMeta {
                    name: "Jean Valjean".into(),
                    aliases: vec!["Valjean".into()],
                    fields: [
                        ("âge".to_string(), "46 ans".to_string()),
                        ("vide".into(), " ".into()),
                    ]
                    .into(),
                },
                notes: "Ancien forçat.".into(),
            }],
        };
        let m = build_message(&ctx, "Relis.");
        assert!(m.contains("âge : 46 ans"));
        assert!(!m.contains("vide :"));
        assert!(m.contains("<selection>\nentra\n</selection>"));
        assert!(m.ends_with("Relis."));
    }
}
