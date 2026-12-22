//! Moteur Claude, par la crate officielle `anthropic`.

use anthropic::Client;
use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig, BetaStopReason,
    BetaThinkingConfigAdaptive, MessageCreateParams,
};

use super::{AiAction, AiReply, INSTRUCTIONS};
use crate::error::{Error, Result};

pub const MODEL: &str = "claude-opus-5-5";

#[derive(Clone)]
pub struct Claude {
    client: Client,
}

impl Claude {
    /// Utilise les identifiants de l'environnement : `ANTHROPIC_API_KEY`, ou la
    /// connexion enregistrée par `ant auth login`.
    pub fn from_env() -> Result<Self> {
        let client = Client::from_env().map_err(|e| {
            Error::Ai(format!(
                "aucun identifiant trouvé ({e}). Connectez-vous avec `ant auth login` \
                 ou définissez ANTHROPIC_API_KEY."
            ))
        })?;
        Ok(Self { client })
    }

    pub(super) async fn ask(
        &self,
        action: &AiAction,
        message: String,
        mut on_text: impl FnMut(&str),
    ) -> Result<AiReply> {
        let effort = if action.needs_deep_analysis() {
            BetaEffortLevel::High
        } else {
            BetaEffortLevel::Medium
        };
        let params = MessageCreateParams::new(MODEL, [BetaMessageParam::user(message)], 32000)
            .system(INSTRUCTIONS)
            .thinking(BetaThinkingConfigAdaptive::new())
            .output_config(BetaOutputConfig::new().effort(effort))
            // Si les garde-fous refusent la demande, l'API la confie à un autre modèle.
            .add_beta("server-side-fallback-2026-07-01")
            .fallbacks(BetaFallbacksParam::Default);

        let ai_error = |e: &dyn std::fmt::Display| Error::Ai(e.to_string());
        let mut stream = self
            .client
            .beta()
            .messages()
            .create_stream(params)
            .accumulate()
            .await
            .map_err(|e| ai_error(&e))?;
        while let Some(event) = stream.try_next().await.map_err(|e| ai_error(&e))? {
            if let Some(text) = event.text_delta() {
                on_text(text);
            }
        }
        let response = stream.final_message().await.map_err(|e| ai_error(&e))?;

        let refused = matches!(response.stop_reason, Some(BetaStopReason::Refusal));
        let mut text = response.text();
        if matches!(response.stop_reason, Some(BetaStopReason::MaxTokens)) {
            text.push_str("\n\n*(Réponse interrompue : elle dépassait la longueur maximale.)*");
        }
        Ok(AiReply {
            text,
            refused,
            model: MODEL.into(),
        })
    }
}
