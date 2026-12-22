//! Moteur local, par une API compatible OpenAI (`POST {url}/chat/completions`) :
//! Unsloth Studio (`unsloth studio --api-only -H 127.0.0.1 -p 8888`), vLLM,
//! llama.cpp, Ollama, LM Studio…
//!
//! - clé facultative, envoyée en `Authorization: Bearer` ;
//! - réponse diffusée (SSE : `data: {…}` puis `data: [DONE]`) ;
//! - pour les modèles Qwen, la réflexion se règle par
//!   `chat_template_kwargs.enable_thinking` ; un bloc `<think>…</think>` qui passerait
//!   quand même est retiré de la réponse, comme les champs `reasoning_content`.

use std::time::Duration;

use futures_util::StreamExt;
use serde::Serialize;
use serde_json::{Value, json};

use super::{AiReply, INSTRUCTIONS};
use crate::error::{Error, Result};
use crate::settings::LocalSettings;

pub struct Local {
    http: reqwest::Client,
    url: String,
    model: String,
    key: Option<String>,
    thinking: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerStatus {
    /// Modèles servis, d'après `GET {url}/models`.
    pub models: Vec<String>,
}

impl Local {
    pub fn new(s: &LocalSettings) -> Result<Self> {
        let url = s.url.trim().trim_end_matches('/').to_string();
        if url.is_empty() {
            return Err(Error::Ai(
                "l'adresse du serveur local n'est pas réglée".into(),
            ));
        }
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            // Un gros modèle local peut mettre longtemps à répondre.
            .read_timeout(Duration::from_secs(s.timeout_seconds.max(30)))
            .build()
            .map_err(|e| Error::Ai(e.to_string()))?;
        Ok(Self {
            http,
            url,
            model: s.model.trim().to_string(),
            key: s.effective_key(),
            thinking: s.thinking,
        })
    }

    fn authorize(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.key {
            Some(key) => req.bearer_auth(key),
            None => req,
        }
    }

    /// Vérifie la connexion et liste les modèles servis.
    pub async fn probe(&self) -> Result<ServerStatus> {
        let response = self
            .authorize(self.http.get(format!("{}/models", self.url)))
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(transport_error)?;
        let body: Value = check_status(response)
            .await?
            .json()
            .await
            .map_err(transport_error)?;
        let models = body["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str().map(String::from))
            .collect();
        Ok(ServerStatus { models })
    }

    /// Le modèle réglé, ou à défaut le premier modèle servi.
    async fn model(&self) -> Result<String> {
        if !self.model.is_empty() {
            return Ok(self.model.clone());
        }
        self.probe()
            .await?
            .models
            .into_iter()
            .next()
            .ok_or_else(|| Error::Ai("le serveur local ne sert aucun modèle".into()))
    }

    pub(super) async fn ask(
        &self,
        message: String,
        mut on_text: impl FnMut(&str),
    ) -> Result<AiReply> {
        let model = self.model().await?;
        let body = json!({
            "model": model,
            "messages": [
                { "role": "system", "content": INSTRUCTIONS },
                { "role": "user", "content": message },
            ],
            "max_tokens": 8000,
            "stream": true,
            "chat_template_kwargs": { "enable_thinking": self.thinking },
        });
        let response = self
            .authorize(self.http.post(format!("{}/chat/completions", self.url)))
            .json(&body)
            .send()
            .await
            .map_err(transport_error)?;
        let response = check_status(response).await?;

        let mut sse = Sse::default();
        let mut filter = ThinkingFilter::default();
        let mut text = String::new();
        let mut finish: Option<String> = None;
        let mut bytes = response.bytes_stream();
        'stream: while let Some(chunk) = bytes.next().await {
            let chunk = chunk.map_err(transport_error)?;
            for data in sse.push(&chunk) {
                if data.trim() == "[DONE]" {
                    break 'stream;
                }
                let v: Value = serde_json::from_str(&data)
                    .map_err(|e| Error::Ai(format!("réponse illisible du serveur local : {e}")))?;
                if let Some(msg) = v["error"]["message"].as_str() {
                    return Err(Error::Ai(format!("serveur local : {msg}")));
                }
                let choice = &v["choices"][0];
                if let Some(delta) = choice["delta"]["content"].as_str() {
                    let visible = filter.filter(delta);
                    if !visible.is_empty() {
                        on_text(&visible);
                        text.push_str(&visible);
                    }
                }
                if let Some(f) = choice["finish_reason"].as_str() {
                    finish = Some(f.to_string());
                }
            }
        }
        let rest = filter.finish();
        if !rest.is_empty() {
            on_text(&rest);
            text.push_str(&rest);
        }
        if finish.as_deref() == Some("length") {
            text.push_str("\n\n*(Réponse interrompue : elle dépassait la longueur maximale.)*");
        }
        Ok(AiReply {
            text: text.trim().to_string(),
            refused: false,
            model,
        })
    }
}

fn transport_error(e: reqwest::Error) -> Error {
    if e.is_connect() {
        Error::Ai(format!(
            "impossible de joindre le serveur local ({e}). Est-il lancé ?"
        ))
    } else if e.is_timeout() {
        Error::Ai("le serveur local n'a pas répondu à temps".into())
    } else {
        Error::Ai(e.to_string())
    }
}

async fn check_status(r: reqwest::Response) -> Result<reqwest::Response> {
    let status = r.status();
    if status.is_success() {
        return Ok(r);
    }
    let body = r.text().await.unwrap_or_default();
    let detail = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(String::from))
        .unwrap_or(body);
    Err(Error::Ai(match status.as_u16() {
        401 | 403 => format!("le serveur local refuse la clé d'API ({detail})"),
        404 => format!("adresse ou modèle inconnu du serveur local ({detail})"),
        _ => format!("serveur local, erreur {status} : {detail}"),
    }))
}

/// Découpe un flux SSE en charges utiles `data:`.
#[derive(Default)]
struct Sse {
    buffer: Vec<u8>,
}

impl Sse {
    fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buffer.extend_from_slice(bytes);
        let mut output = Vec::new();
        // Un événement se termine par une ligne vide.
        while let Some(end) = find_event_end(&self.buffer) {
            let event: Vec<u8> = self.buffer.drain(..end.1).collect();
            let text = String::from_utf8_lossy(&event[..end.0]);
            let data: Vec<&str> = text
                .lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .map(|l| l.strip_prefix(' ').unwrap_or(l))
                .collect();
            if !data.is_empty() {
                output.push(data.join("\n"));
            }
        }
        output
    }
}

/// Position de la fin d'un événement : (fin du contenu, fin du séparateur).
fn find_event_end(b: &[u8]) -> Option<(usize, usize)> {
    for i in 0..b.len() {
        if b[i..].starts_with(b"\r\n\r\n") {
            return Some((i, i + 4));
        }
        if b[i..].starts_with(b"\n\n") {
            return Some((i, i + 2));
        }
    }
    None
}

/// Retire un bloc `<think>…</think>` en tête de réponse, même découpé entre plusieurs fragments.
#[derive(Default)]
struct ThinkingFilter {
    buffer: String,
    state: FilterState,
}

#[derive(Default, PartialEq)]
enum FilterState {
    /// Début de réponse : on ne sait pas encore s'il y a un bloc de réflexion.
    #[default]
    Start,
    InThinking,
    Text,
}

const OPEN: &str = "<think>";
const CLOSE: &str = "</think>";

impl ThinkingFilter {
    fn filter(&mut self, fragment: &str) -> String {
        if self.state == FilterState::Text {
            return fragment.to_string();
        }
        self.buffer.push_str(fragment);
        loop {
            match self.state {
                FilterState::Start => {
                    let t = self.buffer.trim_start();
                    if let Some(after) = t.strip_prefix(OPEN) {
                        self.buffer = after.to_string();
                        self.state = FilterState::InThinking;
                    } else if t.contains(CLOSE) {
                        // Balise ouvrante placée par le gabarit, hors de la réponse (Qwen3).
                        self.state = FilterState::InThinking;
                    } else if OPEN.starts_with(t) || t.is_empty() {
                        return String::new(); // encore incertain
                    } else {
                        self.state = FilterState::Text;
                        return std::mem::take(&mut self.buffer);
                    }
                }
                FilterState::InThinking => {
                    if let Some(i) = self.buffer.find(CLOSE) {
                        let rest = self.buffer[i + CLOSE.len()..].trim_start().to_string();
                        self.buffer.clear();
                        self.state = FilterState::Text;
                        return rest;
                    }
                    return String::new();
                }
                FilterState::Text => return std::mem::take(&mut self.buffer),
            }
        }
    }

    /// Fin du flux : ce qui reste en attente est du texte, sauf une réflexion non refermée.
    fn finish(&mut self) -> String {
        match self.state {
            FilterState::InThinking => String::new(),
            _ => std::mem::take(&mut self.buffer),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter_all(fragments: &[&str]) -> String {
        let mut f = ThinkingFilter::default();
        let mut s: String = fragments.iter().map(|x| f.filter(x)).collect();
        s.push_str(&f.finish());
        s
    }

    #[test]
    fn thinking_removed() {
        assert_eq!(
            filter_all(&["<thi", "nk>je réfléchis</th", "ink>\n\nBonjour"]),
            "Bonjour"
        );
        assert_eq!(
            filter_all(&["réflexion sans ouverture</think>Texte"]),
            "Texte"
        );
        assert_eq!(filter_all(&["Bon", "jour"]), "Bonjour");
        assert_eq!(filter_all(&["<", "b>gras</b>"]), "<b>gras</b>");
        assert_eq!(filter_all(&["<think>tronquée"]), "");
    }

    #[test]
    fn sse_splitting() {
        let mut sse = Sse::default();
        assert!(sse.push(b"data: {\"a\":").is_empty());
        let e = sse.push(b"1}\n\n: commentaire\n\ndata: [DONE]\r\n\r\n");
        assert_eq!(e, vec!["{\"a\":1}".to_string(), "[DONE]".to_string()]);
    }
}
