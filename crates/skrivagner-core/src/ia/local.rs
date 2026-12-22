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

use super::{CONSIGNES, Reponse};
use crate::erreur::{Erreur, Resultat};
use crate::reglages::ReglagesLocal;

pub struct Local {
    http: reqwest::Client,
    url: String,
    modele: String,
    cle: Option<String>,
    reflexion: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EtatServeur {
    /// Modèles servis, d'après `GET {url}/models`.
    pub modeles: Vec<String>,
}

impl Local {
    pub fn nouveau(r: &ReglagesLocal) -> Resultat<Self> {
        let url = r.url.trim().trim_end_matches('/').to_string();
        if url.is_empty() {
            return Err(Erreur::Ia(
                "l'adresse du serveur local n'est pas réglée".into(),
            ));
        }
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            // Un gros modèle local peut mettre longtemps à répondre.
            .read_timeout(Duration::from_secs(r.delai_secondes.max(30)))
            .build()
            .map_err(|e| Erreur::Ia(e.to_string()))?;
        Ok(Self {
            http,
            url,
            modele: r.modele.trim().to_string(),
            cle: r.cle_effective(),
            reflexion: r.reflexion,
        })
    }

    fn requete(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.cle {
            Some(cle) => req.bearer_auth(cle),
            None => req,
        }
    }

    /// Vérifie la connexion et liste les modèles servis.
    pub async fn sonder(&self) -> Resultat<EtatServeur> {
        let reponse = self
            .requete(self.http.get(format!("{}/models", self.url)))
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(erreur_transport)?;
        let corps: Value = verifier(reponse)
            .await?
            .json()
            .await
            .map_err(erreur_transport)?;
        let modeles = corps["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str().map(String::from))
            .collect();
        Ok(EtatServeur { modeles })
    }

    /// Le modèle réglé, ou à défaut le premier modèle servi.
    async fn modele(&self) -> Resultat<String> {
        if !self.modele.is_empty() {
            return Ok(self.modele.clone());
        }
        self.sonder()
            .await?
            .modeles
            .into_iter()
            .next()
            .ok_or_else(|| Erreur::Ia("le serveur local ne sert aucun modèle".into()))
    }

    pub(super) async fn demander(
        &self,
        message: String,
        mut sur_texte: impl FnMut(&str),
    ) -> Resultat<Reponse> {
        let modele = self.modele().await?;
        let corps = json!({
            "model": modele,
            "messages": [
                { "role": "system", "content": CONSIGNES },
                { "role": "user", "content": message },
            ],
            "max_tokens": 8000,
            "stream": true,
            "chat_template_kwargs": { "enable_thinking": self.reflexion },
        });
        let reponse = self
            .requete(self.http.post(format!("{}/chat/completions", self.url)))
            .json(&corps)
            .send()
            .await
            .map_err(erreur_transport)?;
        let reponse = verifier(reponse).await?;

        let mut sse = Sse::default();
        let mut filtre = FiltreReflexion::default();
        let mut texte = String::new();
        let mut fin: Option<String> = None;
        let mut octets = reponse.bytes_stream();
        'flux: while let Some(morceau) = octets.next().await {
            let morceau = morceau.map_err(erreur_transport)?;
            for donnees in sse.pousser(&morceau) {
                if donnees.trim() == "[DONE]" {
                    break 'flux;
                }
                let v: Value = serde_json::from_str(&donnees)
                    .map_err(|e| Erreur::Ia(format!("réponse illisible du serveur local : {e}")))?;
                if let Some(msg) = v["error"]["message"].as_str() {
                    return Err(Erreur::Ia(format!("serveur local : {msg}")));
                }
                let choix = &v["choices"][0];
                if let Some(delta) = choix["delta"]["content"].as_str() {
                    let visible = filtre.filtrer(delta);
                    if !visible.is_empty() {
                        sur_texte(&visible);
                        texte.push_str(&visible);
                    }
                }
                if let Some(f) = choix["finish_reason"].as_str() {
                    fin = Some(f.to_string());
                }
            }
        }
        let reste = filtre.terminer();
        if !reste.is_empty() {
            sur_texte(&reste);
            texte.push_str(&reste);
        }
        if fin.as_deref() == Some("length") {
            texte.push_str("\n\n*(Réponse interrompue : elle dépassait la longueur maximale.)*");
        }
        Ok(Reponse {
            texte: texte.trim().to_string(),
            refus: false,
            modele,
        })
    }
}

fn erreur_transport(e: reqwest::Error) -> Erreur {
    if e.is_connect() {
        Erreur::Ia(format!(
            "impossible de joindre le serveur local ({e}). Est-il lancé ?"
        ))
    } else if e.is_timeout() {
        Erreur::Ia("le serveur local n'a pas répondu à temps".into())
    } else {
        Erreur::Ia(e.to_string())
    }
}

async fn verifier(r: reqwest::Response) -> Resultat<reqwest::Response> {
    let statut = r.status();
    if statut.is_success() {
        return Ok(r);
    }
    let corps = r.text().await.unwrap_or_default();
    let detail = serde_json::from_str::<Value>(&corps)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(String::from))
        .unwrap_or(corps);
    Err(Erreur::Ia(match statut.as_u16() {
        401 | 403 => format!("le serveur local refuse la clé d'API ({detail})"),
        404 => format!("adresse ou modèle inconnu du serveur local ({detail})"),
        _ => format!("serveur local, erreur {statut} : {detail}"),
    }))
}

/// Découpe un flux SSE en charges utiles `data:`.
#[derive(Default)]
struct Sse {
    tampon: Vec<u8>,
}

impl Sse {
    fn pousser(&mut self, octets: &[u8]) -> Vec<String> {
        self.tampon.extend_from_slice(octets);
        let mut sortie = Vec::new();
        // Un événement se termine par une ligne vide.
        while let Some(fin) = trouver_fin_evenement(&self.tampon) {
            let evenement: Vec<u8> = self.tampon.drain(..fin.1).collect();
            let texte = String::from_utf8_lossy(&evenement[..fin.0]);
            let donnees: Vec<&str> = texte
                .lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .map(|l| l.strip_prefix(' ').unwrap_or(l))
                .collect();
            if !donnees.is_empty() {
                sortie.push(donnees.join("\n"));
            }
        }
        sortie
    }
}

/// Position de la fin d'un événement : (fin du contenu, fin du séparateur).
fn trouver_fin_evenement(b: &[u8]) -> Option<(usize, usize)> {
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
struct FiltreReflexion {
    tampon: String,
    etat: EtatFiltre,
}

#[derive(Default, PartialEq)]
enum EtatFiltre {
    /// Début de réponse : on ne sait pas encore s'il y a un bloc de réflexion.
    #[default]
    Debut,
    DansReflexion,
    Texte,
}

const OUVRE: &str = "<think>";
const FERME: &str = "</think>";

impl FiltreReflexion {
    fn filtrer(&mut self, fragment: &str) -> String {
        if self.etat == EtatFiltre::Texte {
            return fragment.to_string();
        }
        self.tampon.push_str(fragment);
        loop {
            match self.etat {
                EtatFiltre::Debut => {
                    let t = self.tampon.trim_start();
                    if let Some(apres) = t.strip_prefix(OUVRE) {
                        self.tampon = apres.to_string();
                        self.etat = EtatFiltre::DansReflexion;
                    } else if t.contains(FERME) {
                        // Balise ouvrante placée par le gabarit, hors de la réponse (Qwen3).
                        self.etat = EtatFiltre::DansReflexion;
                    } else if OUVRE.starts_with(t) || t.is_empty() {
                        return String::new(); // encore incertain
                    } else {
                        self.etat = EtatFiltre::Texte;
                        return std::mem::take(&mut self.tampon);
                    }
                }
                EtatFiltre::DansReflexion => {
                    if let Some(i) = self.tampon.find(FERME) {
                        let reste = self.tampon[i + FERME.len()..].trim_start().to_string();
                        self.tampon.clear();
                        self.etat = EtatFiltre::Texte;
                        return reste;
                    }
                    return String::new();
                }
                EtatFiltre::Texte => return std::mem::take(&mut self.tampon),
            }
        }
    }

    /// Fin du flux : ce qui reste en attente est du texte, sauf une réflexion non refermée.
    fn terminer(&mut self) -> String {
        match self.etat {
            EtatFiltre::DansReflexion => String::new(),
            _ => std::mem::take(&mut self.tampon),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filtrer_tout(fragments: &[&str]) -> String {
        let mut f = FiltreReflexion::default();
        let mut s: String = fragments.iter().map(|x| f.filtrer(x)).collect();
        s.push_str(&f.terminer());
        s
    }

    #[test]
    fn reflexion_retiree() {
        assert_eq!(
            filtrer_tout(&["<thi", "nk>je réfléchis</th", "ink>\n\nBonjour"]),
            "Bonjour"
        );
        assert_eq!(
            filtrer_tout(&["réflexion sans ouverture</think>Texte"]),
            "Texte"
        );
        assert_eq!(filtrer_tout(&["Bon", "jour"]), "Bonjour");
        assert_eq!(filtrer_tout(&["<", "b>gras</b>"]), "<b>gras</b>");
        assert_eq!(filtrer_tout(&["<think>tronquée"]), "");
    }

    #[test]
    fn decoupage_sse() {
        let mut sse = Sse::default();
        assert!(sse.pousser(b"data: {\"a\":").is_empty());
        let e = sse.pousser(b"1}\n\n: commentaire\n\ndata: [DONE]\r\n\r\n");
        assert_eq!(e, vec!["{\"a\":1}".to_string(), "[DONE]".to_string()]);
    }
}
