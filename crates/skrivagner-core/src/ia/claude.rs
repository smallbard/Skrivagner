//! Moteur Claude, par la crate officielle `anthropic`.

use anthropic::Client;
use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig, BetaStopReason,
    BetaThinkingConfigAdaptive, MessageCreateParams,
};

use super::{Action, CONSIGNES, Reponse};
use crate::erreur::{Erreur, Resultat};

pub const MODELE: &str = "claude-opus-5-5";

#[derive(Clone)]
pub struct Claude {
    client: Client,
}

impl Claude {
    /// Utilise les identifiants de l'environnement : `ANTHROPIC_API_KEY`, ou la
    /// connexion enregistrée par `ant auth login`.
    pub fn depuis_env() -> Resultat<Self> {
        let client = Client::from_env().map_err(|e| {
            Erreur::Ia(format!(
                "aucun identifiant trouvé ({e}). Connectez-vous avec `ant auth login` \
                 ou définissez ANTHROPIC_API_KEY."
            ))
        })?;
        Ok(Self { client })
    }

    pub(super) async fn demander(
        &self,
        action: &Action,
        message: String,
        mut sur_texte: impl FnMut(&str),
    ) -> Resultat<Reponse> {
        let effort = if action.analyse_fine() {
            BetaEffortLevel::High
        } else {
            BetaEffortLevel::Medium
        };
        let params = MessageCreateParams::new(MODELE, [BetaMessageParam::user(message)], 32000)
            .system(CONSIGNES)
            .thinking(BetaThinkingConfigAdaptive::new())
            .output_config(BetaOutputConfig::new().effort(effort))
            // Si les garde-fous refusent la demande, l'API la confie à un autre modèle.
            .add_beta("server-side-fallback-2026-07-01")
            .fallbacks(BetaFallbacksParam::Default);

        let ia = |e: &dyn std::fmt::Display| Erreur::Ia(e.to_string());
        let mut flux = self
            .client
            .beta()
            .messages()
            .create_stream(params)
            .accumulate()
            .await
            .map_err(|e| ia(&e))?;
        while let Some(evenement) = flux.try_next().await.map_err(|e| ia(&e))? {
            if let Some(texte) = evenement.text_delta() {
                sur_texte(texte);
            }
        }
        let reponse = flux.final_message().await.map_err(|e| ia(&e))?;

        let refus = matches!(reponse.stop_reason, Some(BetaStopReason::Refusal));
        let mut texte = reponse.text();
        if matches!(reponse.stop_reason, Some(BetaStopReason::MaxTokens)) {
            texte.push_str("\n\n*(Réponse interrompue : elle dépassait la longueur maximale.)*");
        }
        Ok(Reponse {
            texte,
            refus,
            modele: MODELE.into(),
        })
    }
}
