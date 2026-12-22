//! Client du correcteur Grammalecte (https://grammalecte.net, licence GPL 3),
//! par son serveur HTTP local :
//!
//! ```sh
//! python3 grammalecte-server.py -ht 127.0.0.1 -p 8080
//! ```
//!
//! API (relevée dans `grammalecte-server.py`, version 2.3.0) :
//! - `POST /gc_text/fr`, formulaire `text` (+ `options` en JSON facultatif) : le texte est
//!   découpé en paragraphes sur `\n` ; seuls les paragraphes fautifs sont renvoyés, avec
//!   `iParagraph` (à partir de 1), `lGrammarErrors` (`nStart`, `nEnd`, `sRuleId`, `sType`,
//!   `sMessage`, `aSuggestions`) et `lSpellingErrors` (jetons : `sValue`, `nStart`, `nEnd`) ;
//! - les positions sont des indices de chaîne Python, donc en points de code ;
//! - les fautes d'orthographe arrivent sans suggestions : `POST /suggest/fr`, formulaire
//!   `token`, renvoie `{"suggestions": [...]}` ;
//! - `GET /get_options/fr` sert de sonde.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Au-delà, on ne demande plus de suggestions orthographiques (une requête par mot).
const MAX_SUGGESTIONS: usize = 40;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    Spelling,
    Grammar,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Issue {
    /// Index dans les paragraphes envoyés.
    pub paragraph: usize,
    /// Positions en unités UTF-16 dans le paragraphe (comme les chaînes JavaScript).
    pub start: usize,
    pub end: usize,
    pub kind: IssueKind,
    pub message: String,
    pub suggestions: Vec<String>,
    pub rule: Option<String>,
}

pub struct Grammalecte {
    http: reqwest::Client,
    url: String,
    /// Mots (en minuscules) à ne jamais signaler comme inconnus : noms des personnages, lieux…
    ignored: std::collections::HashSet<String>,
}

#[derive(Deserialize)]
struct TextResponse {
    #[serde(default)]
    error: String,
    #[serde(default)]
    data: Vec<RawParagraph>,
}

#[derive(Deserialize)]
struct RawParagraph {
    #[serde(rename = "iParagraph")]
    index: usize,
    #[serde(default, rename = "lGrammarErrors")]
    grammar: Vec<GrammarError>,
    #[serde(default, rename = "lSpellingErrors")]
    spelling: Vec<SpellingError>,
}

#[derive(Deserialize)]
struct GrammarError {
    #[serde(rename = "nStart")]
    start: usize,
    #[serde(rename = "nEnd")]
    end: usize,
    #[serde(default, rename = "sMessage")]
    message: String,
    #[serde(default, rename = "aSuggestions")]
    suggestions: Vec<String>,
    #[serde(default, rename = "sRuleId")]
    rule: Option<String>,
}

#[derive(Deserialize)]
struct SpellingError {
    #[serde(rename = "nStart")]
    start: usize,
    #[serde(rename = "nEnd")]
    end: usize,
    #[serde(default, rename = "sValue")]
    value: String,
}

impl Grammalecte {
    pub fn new(url: &str) -> Result<Self> {
        let url = url.trim().trim_end_matches('/').to_string();
        if url.is_empty() {
            return Err(Error::Invalid(
                "l'adresse de Grammalecte n'est pas réglée".into(),
            ));
        }
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(Self {
            http,
            url,
            ignored: Default::default(),
        })
    }

    /// Ne signale plus ces mots comme fautes d'orthographe (la casse est ignorée).
    pub fn ignore(mut self, words: impl IntoIterator<Item = String>) -> Self {
        self.ignored
            .extend(words.into_iter().map(|w| w.to_lowercase()));
        self
    }

    pub async fn probe(&self) -> Result<()> {
        let r = self
            .http
            .get(format!("{}/get_options/fr", self.url))
            .send()
            .await
            .map_err(transport_error)?;
        if r.status().is_success() {
            Ok(())
        } else {
            Err(Error::Invalid(format!("Grammalecte répond {}", r.status())))
        }
    }

    pub async fn check(&self, paragraphs: &[String]) -> Result<Vec<Issue>> {
        if paragraphs.iter().all(|p| p.trim().is_empty()) {
            return Ok(Vec::new());
        }
        let text = prepare(paragraphs);
        let body = self
            .http
            .post(format!("{}/gc_text/fr", self.url))
            .form(&[("text", text.as_str())])
            .send()
            .await
            .map_err(transport_error)?
            .text()
            .await
            .map_err(transport_error)?;
        let mut issues = parse(&body, paragraphs)?;
        // Ici, `message` contient encore le mot inconnu.
        issues.retain(|i| {
            i.kind != IssueKind::Spelling || !self.ignored.contains(&i.message.to_lowercase())
        });

        // Suggestions orthographiques, mot par mot (avec un cache pour les répétitions).
        let mut cache: std::collections::HashMap<String, Vec<String>> = Default::default();
        let mut requests = 0;
        for issue in issues.iter_mut().filter(|i| i.kind == IssueKind::Spelling) {
            let word = issue.message.clone();
            if let Some(s) = cache.get(&word) {
                issue.suggestions = s.clone();
            } else if requests < MAX_SUGGESTIONS {
                requests += 1;
                let s = self.suggest(&word).await.unwrap_or_default();
                cache.insert(word, s.clone());
                issue.suggestions = s;
            }
            issue.message = format!("Mot inconnu : « {} »", issue.message);
        }
        Ok(issues)
    }

    async fn suggest(&self, word: &str) -> Result<Vec<String>> {
        #[derive(Deserialize)]
        struct S {
            #[serde(default)]
            suggestions: Vec<String>,
        }
        let s: S = self
            .http
            .post(format!("{}/suggest/fr", self.url))
            .form(&[("token", word)])
            .send()
            .await
            .map_err(transport_error)?
            .json()
            .await
            .map_err(transport_error)?;
        Ok(s.suggestions)
    }
}

/// Un paragraphe ne doit pas contenir de fin de ligne, sinon le serveur le découperait
/// et les index ne correspondraient plus. Une espace a la même longueur.
fn prepare(paragraphs: &[String]) -> String {
    paragraphs
        .iter()
        .map(|p| p.replace(['\r', '\n'], " "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Analyse la réponse de `/gc_text/fr`. Pour les fautes d'orthographe, `message`
/// contient provisoirement le mot fautif.
fn parse(json: &str, paragraphs: &[String]) -> Result<Vec<Issue>> {
    let r: TextResponse = serde_json::from_str(json)
        .map_err(|e| Error::Invalid(format!("réponse de Grammalecte illisible : {e}")))?;
    if !r.error.is_empty() && r.data.is_empty() {
        return Err(Error::Invalid(format!("Grammalecte : {}", r.error)));
    }
    let mut issues = Vec::new();
    for p in r.data {
        let Some(index) = p.index.checked_sub(1) else {
            continue;
        };
        let Some(text) = paragraphs.get(index) else {
            continue;
        };
        let u16 = |pos: usize| to_utf16(text, pos);
        for g in p.grammar {
            issues.push(Issue {
                paragraph: index,
                start: u16(g.start),
                end: u16(g.end),
                kind: IssueKind::Grammar,
                message: g.message,
                suggestions: g.suggestions,
                rule: g.rule,
            });
        }
        for s in p.spelling {
            issues.push(Issue {
                paragraph: index,
                start: u16(s.start),
                end: u16(s.end),
                kind: IssueKind::Spelling,
                message: s.value,
                suggestions: Vec::new(),
                rule: None,
            });
        }
    }
    issues.sort_by_key(|i| (i.paragraph, i.start));
    Ok(issues)
}

/// Convertit une position en points de code en position en unités UTF-16.
fn to_utf16(text: &str, code_points: usize) -> usize {
    text.chars().take(code_points).map(char::len_utf16).sum()
}

fn transport_error(e: reqwest::Error) -> Error {
    if e.is_connect() {
        Error::Invalid(format!(
            "impossible de joindre Grammalecte ({e}). Le serveur est-il lancé ?"
        ))
    } else if e.is_timeout() {
        Error::Invalid("Grammalecte n'a pas répondu à temps".into())
    } else {
        Error::Invalid(format!("Grammalecte : {e}"))
    }
}

/// Nombre de processus d'analyse : un seul auteur écrit à la fois, et chaque
/// processus charge ses propres dictionnaires en mémoire.
const PROCESSES: u32 = 2;

/// Commande pour lancer le serveur à partir du dossier d'installation de Grammalecte
/// (celui qui contient `grammalecte-server.py`).
pub fn server_command(folder: &Path, port: u16) -> std::process::Command {
    let mut c = std::process::Command::new(if cfg!(windows) { "python" } else { "python3" });
    c.current_dir(folder)
        .arg(folder.join("grammalecte-server.py"))
        .args([
            "-ht",
            "127.0.0.1",
            "-p",
            &port.to_string(),
            "-mp",
            &PROCESSES.to_string(),
        ]);
    // Le serveur crée des processus d'analyse (multiprocessing) : on le place dans
    // son propre groupe pour pouvoir tous les arrêter ensemble.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c
}

/// Serveur Grammalecte lancé par l'application, arrêté (avec ses processus
/// d'analyse) quand la valeur est abandonnée.
pub struct Server {
    child: std::process::Child,
}

impl Server {
    pub fn launch(folder: &Path, port: u16) -> std::io::Result<Self> {
        Ok(Server {
            child: server_command(folder, port).spawn()?,
        })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            // Groupe créé par `process_group(0)` : son identifiant est celui du chef.
            if let Ok(group) = i32::try_from(self.child.id()) {
                // SAFETY: simple envoi de signal, sans mémoire partagée.
                unsafe { libc::kill(-group, libc::SIGTERM) };
            }
        }
        #[cfg(not(unix))]
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Forme produite par `parseText` de grammalecte-server.py.
    const RESPONSE: &str = r##"{ "program": "grammalecte-fr", "version": "2.3.0", "lang": "fr", "error": "", "data" : [
{"iParagraph": 2, "lGrammarErrors": [{"nStart": 6, "nEnd": 10, "sLineId": "#1", "sRuleId": "gn_1", "sType": "gn", "aColor": null, "sMessage": "Accord de genre erroné.", "aSuggestions": ["belle"], "URL": ""}], "lSpellingErrors": [{"i": 3, "sType": "WORD", "sValue": "chatt", "nStart": 11, "nEnd": 16}]}
]}
"##;

    #[test]
    fn parsing_and_positions() {
        let paragraphs = vec![
            "Tout va bien.".to_string(),
            // L'emoji compte 1 point de code mais 2 unités UTF-16.
            "😀 Une beau chatt.".to_string(),
        ];
        let i = parse(RESPONSE, &paragraphs).unwrap();
        assert_eq!(i.len(), 2);
        assert_eq!((i[0].paragraph, i[0].start, i[0].end), (1, 7, 11));
        assert_eq!(i[0].kind, IssueKind::Grammar);
        assert_eq!(i[0].suggestions, vec!["belle"]);
        assert_eq!(i[1].kind, IssueKind::Spelling);
        assert_eq!(i[1].message, "chatt");
        let utf16: Vec<u16> = paragraphs[1].encode_utf16().collect();
        assert_eq!(
            String::from_utf16(&utf16[i[1].start..i[1].end]).unwrap(),
            "chatt"
        );
    }

    #[test]
    fn paragraphs_without_line_breaks() {
        let t = prepare(&["a\nb".into(), "c\r".into()]);
        assert_eq!(t, "a b\nc ");
    }

    #[test]
    fn server_error() {
        assert!(parse(r#"{"error": "Analysis aborted"}"#, &[]).is_err());
    }

    /// `SKRIVAGNER_GRAMMALECTE_URL=http://127.0.0.1:8080 cargo test -p skrivagner-core grammalecte -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn real_server() {
        let url = std::env::var("SKRIVAGNER_GRAMMALECTE_URL").expect("SKRIVAGNER_GRAMMALECTE_URL");
        let g = Grammalecte::new(&url).unwrap();
        g.probe().await.unwrap();
        let p = vec![
            "Il est parti\u{202F}! Elle disait\u{00A0}: «\u{00A0}viens\u{00A0}».".to_string(),
            "Les chat sont noirs. Il mangeat une pomne.".to_string(),
        ];
        let issues = g.check(&p).await.unwrap();
        println!("{issues:#?}");
        assert!(
            issues.iter().all(|i| i.paragraph == 1),
            "typographie correcte signalée à tort"
        );
        assert!(issues.iter().any(|i| i.kind == IssueKind::Spelling));
    }

    /// Les noms des fiches ne sont pas signalés, mais une vraie coquille l'est toujours.
    #[tokio::test]
    #[ignore]
    async fn ignored_names() {
        let url = std::env::var("SKRIVAGNER_GRAMMALECTE_URL").expect("SKRIVAGNER_GRAMMALECTE_URL");
        let p = vec!["Soazig et Okafor quittèrent Kêr-Is sans instrumetns.".to_string()];
        let raw = Grammalecte::new(&url).unwrap().check(&p).await.unwrap();
        assert!(raw.iter().any(|i| i.message.contains("Soazig")));
        let issues = Grammalecte::new(&url)
            .unwrap()
            .ignore(["Soazig", "okafor", "Kêr-Is"].map(String::from))
            .check(&p)
            .await
            .unwrap();
        let words: Vec<&str> = issues.iter().map(|i| i.message.as_str()).collect();
        assert_eq!(words, ["Mot inconnu : « instrumetns »"], "{words:?}");
    }

    /// Lance le serveur depuis son dossier d'installation, attend qu'il réponde,
    /// puis vérifie qu'à l'arrêt aucun processus du groupe ne survit.
    /// `SKRIVAGNER_GRAMMALECTE_DIR=~/.local/share/grammalecte cargo test -p skrivagner-core launch -- --ignored`
    #[cfg(unix)]
    #[tokio::test]
    #[ignore]
    async fn launch_and_stop() {
        let folder =
            std::env::var("SKRIVAGNER_GRAMMALECTE_DIR").expect("SKRIVAGNER_GRAMMALECTE_DIR");
        let port = 18_473;
        let server = Server::launch(Path::new(&folder), port).unwrap();
        let group = server.pid() as i32;
        let g = Grammalecte::new(&format!("http://127.0.0.1:{port}")).unwrap();
        let mut ready = false;
        for _ in 0..60 {
            if g.probe().await.is_ok() {
                ready = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        assert!(ready, "le serveur n'a pas démarré");
        // Une analyse fait naître les processus d'analyse.
        g.check(&["Les chat dorment.".to_string()]).await.unwrap();
        drop(server);
        std::thread::sleep(std::time::Duration::from_millis(500));
        // SAFETY: signal 0 = simple test d'existence du groupe.
        let alive = unsafe { libc::kill(-group, 0) } == 0;
        assert!(!alive, "des processus Grammalecte ont survécu à l'arrêt");
    }
}
