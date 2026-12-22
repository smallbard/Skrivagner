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

use crate::erreur::{Erreur, Resultat};

/// Au-delà, on ne demande plus de suggestions orthographiques (une requête par mot).
const SUGGESTIONS_MAX: usize = 40;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GenreFaute {
    Orthographe,
    Grammaire,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Faute {
    /// Index dans les paragraphes envoyés.
    pub paragraphe: usize,
    /// Positions en unités UTF-16 dans le paragraphe (comme les chaînes JavaScript).
    pub debut: usize,
    pub fin: usize,
    pub genre: GenreFaute,
    pub message: String,
    pub suggestions: Vec<String>,
    pub regle: Option<String>,
}

pub struct Grammalecte {
    http: reqwest::Client,
    url: String,
    /// Mots (en minuscules) à ne jamais signaler comme inconnus : noms des personnages, lieux…
    ignores: std::collections::HashSet<String>,
}

#[derive(Deserialize)]
struct ReponseTexte {
    #[serde(default)]
    error: String,
    #[serde(default)]
    data: Vec<ParagrapheBrut>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParagrapheBrut {
    #[serde(rename = "iParagraph")]
    i_paragraph: usize,
    #[serde(default, rename = "lGrammarErrors")]
    grammaire: Vec<FauteGrammaire>,
    #[serde(default, rename = "lSpellingErrors")]
    orthographe: Vec<FauteOrthographe>,
}

#[derive(Deserialize)]
struct FauteGrammaire {
    #[serde(rename = "nStart")]
    debut: usize,
    #[serde(rename = "nEnd")]
    fin: usize,
    #[serde(default, rename = "sMessage")]
    message: String,
    #[serde(default, rename = "aSuggestions")]
    suggestions: Vec<String>,
    #[serde(default, rename = "sRuleId")]
    regle: Option<String>,
}

#[derive(Deserialize)]
struct FauteOrthographe {
    #[serde(rename = "nStart")]
    debut: usize,
    #[serde(rename = "nEnd")]
    fin: usize,
    #[serde(default, rename = "sValue")]
    valeur: String,
}

impl Grammalecte {
    pub fn nouveau(url: &str) -> Resultat<Self> {
        let url = url.trim().trim_end_matches('/').to_string();
        if url.is_empty() {
            return Err(Erreur::Invalide(
                "l'adresse de Grammalecte n'est pas réglée".into(),
            ));
        }
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| Erreur::Invalide(e.to_string()))?;
        Ok(Self {
            http,
            url,
            ignores: Default::default(),
        })
    }

    /// Ne signale plus ces mots comme fautes d'orthographe (la casse est ignorée).
    pub fn ignorer(mut self, mots: impl IntoIterator<Item = String>) -> Self {
        self.ignores
            .extend(mots.into_iter().map(|m| m.to_lowercase()));
        self
    }

    pub async fn sonder(&self) -> Resultat<()> {
        let r = self
            .http
            .get(format!("{}/get_options/fr", self.url))
            .send()
            .await
            .map_err(erreur_transport)?;
        if r.status().is_success() {
            Ok(())
        } else {
            Err(Erreur::Invalide(format!(
                "Grammalecte répond {}",
                r.status()
            )))
        }
    }

    pub async fn verifier(&self, paragraphes: &[String]) -> Resultat<Vec<Faute>> {
        if paragraphes.iter().all(|p| p.trim().is_empty()) {
            return Ok(Vec::new());
        }
        let texte = preparer(paragraphes);
        let corps = self
            .http
            .post(format!("{}/gc_text/fr", self.url))
            .form(&[("text", texte.as_str())])
            .send()
            .await
            .map_err(erreur_transport)?
            .text()
            .await
            .map_err(erreur_transport)?;
        let mut fautes = analyser(&corps, paragraphes)?;
        // Ici, `message` contient encore le mot inconnu.
        fautes.retain(|f| {
            f.genre != GenreFaute::Orthographe || !self.ignores.contains(&f.message.to_lowercase())
        });

        // Suggestions orthographiques, mot par mot (avec un cache pour les répétitions).
        let mut cache: std::collections::HashMap<String, Vec<String>> = Default::default();
        let mut demandes = 0;
        for f in fautes
            .iter_mut()
            .filter(|f| f.genre == GenreFaute::Orthographe)
        {
            let mot = f.message.clone();
            if let Some(s) = cache.get(&mot) {
                f.suggestions = s.clone();
            } else if demandes < SUGGESTIONS_MAX {
                demandes += 1;
                let s = self.suggerer(&mot).await.unwrap_or_default();
                cache.insert(mot, s.clone());
                f.suggestions = s;
            }
            f.message = format!("Mot inconnu : « {} »", f.message);
        }
        Ok(fautes)
    }

    async fn suggerer(&self, mot: &str) -> Resultat<Vec<String>> {
        #[derive(Deserialize)]
        struct S {
            #[serde(default)]
            suggestions: Vec<String>,
        }
        let s: S = self
            .http
            .post(format!("{}/suggest/fr", self.url))
            .form(&[("token", mot)])
            .send()
            .await
            .map_err(erreur_transport)?
            .json()
            .await
            .map_err(erreur_transport)?;
        Ok(s.suggestions)
    }
}

/// Un paragraphe ne doit pas contenir de fin de ligne, sinon le serveur le découperait
/// et les index ne correspondraient plus. Une espace a la même longueur.
fn preparer(paragraphes: &[String]) -> String {
    paragraphes
        .iter()
        .map(|p| p.replace(['\r', '\n'], " "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Analyse la réponse de `/gc_text/fr`. Pour les fautes d'orthographe, `message`
/// contient provisoirement le mot fautif.
fn analyser(json: &str, paragraphes: &[String]) -> Resultat<Vec<Faute>> {
    let r: ReponseTexte = serde_json::from_str(json)
        .map_err(|e| Erreur::Invalide(format!("réponse de Grammalecte illisible : {e}")))?;
    if !r.error.is_empty() && r.data.is_empty() {
        return Err(Erreur::Invalide(format!("Grammalecte : {}", r.error)));
    }
    let mut fautes = Vec::new();
    for p in r.data {
        let Some(index) = p.i_paragraph.checked_sub(1) else {
            continue;
        };
        let Some(texte) = paragraphes.get(index) else {
            continue;
        };
        let u16 = |pos: usize| vers_utf16(texte, pos);
        for g in p.grammaire {
            fautes.push(Faute {
                paragraphe: index,
                debut: u16(g.debut),
                fin: u16(g.fin),
                genre: GenreFaute::Grammaire,
                message: g.message,
                suggestions: g.suggestions,
                regle: g.regle,
            });
        }
        for o in p.orthographe {
            fautes.push(Faute {
                paragraphe: index,
                debut: u16(o.debut),
                fin: u16(o.fin),
                genre: GenreFaute::Orthographe,
                message: o.valeur,
                suggestions: Vec::new(),
                regle: None,
            });
        }
    }
    fautes.sort_by_key(|f| (f.paragraphe, f.debut));
    Ok(fautes)
}

/// Convertit une position en points de code en position en unités UTF-16.
fn vers_utf16(texte: &str, points_de_code: usize) -> usize {
    texte
        .chars()
        .take(points_de_code)
        .map(char::len_utf16)
        .sum()
}

fn erreur_transport(e: reqwest::Error) -> Erreur {
    if e.is_connect() {
        Erreur::Invalide(format!(
            "impossible de joindre Grammalecte ({e}). Le serveur est-il lancé ?"
        ))
    } else if e.is_timeout() {
        Erreur::Invalide("Grammalecte n'a pas répondu à temps".into())
    } else {
        Erreur::Invalide(format!("Grammalecte : {e}"))
    }
}

/// Nombre de processus d'analyse : un seul auteur écrit à la fois, et chaque
/// processus charge ses propres dictionnaires en mémoire.
const PROCESSUS: u32 = 2;

/// Commande pour lancer le serveur à partir du dossier d'installation de Grammalecte
/// (celui qui contient `grammalecte-server.py`).
pub fn commande_serveur(dossier: &Path, port: u16) -> std::process::Command {
    let mut c = std::process::Command::new(if cfg!(windows) { "python" } else { "python3" });
    c.current_dir(dossier)
        .arg(dossier.join("grammalecte-server.py"))
        .args([
            "-ht",
            "127.0.0.1",
            "-p",
            &port.to_string(),
            "-mp",
            &PROCESSUS.to_string(),
        ]);
    // Le serveur crée des processus d'analyse (multiprocessing) : on le place dans
    // son propre groupe pour pouvoir tous les arrêter ensemble.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c
}

/// Serveur Grammalecte lancé par l'application, arrêté (avec ses processus
/// d'analyse) quand la valeur est abandonnée.
pub struct Serveur {
    enfant: std::process::Child,
}

impl Serveur {
    pub fn lancer(dossier: &Path, port: u16) -> std::io::Result<Self> {
        Ok(Serveur {
            enfant: commande_serveur(dossier, port).spawn()?,
        })
    }

    pub fn pid(&self) -> u32 {
        self.enfant.id()
    }
}

impl Drop for Serveur {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            // Groupe créé par `process_group(0)` : son identifiant est celui du chef.
            if let Ok(groupe) = i32::try_from(self.enfant.id()) {
                // SAFETY: simple envoi de signal, sans mémoire partagée.
                unsafe { libc::kill(-groupe, libc::SIGTERM) };
            }
        }
        #[cfg(not(unix))]
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Forme produite par `parseText` de grammalecte-server.py.
    const REPONSE: &str = r##"{ "program": "grammalecte-fr", "version": "2.3.0", "lang": "fr", "error": "", "data" : [
{"iParagraph": 2, "lGrammarErrors": [{"nStart": 6, "nEnd": 10, "sLineId": "#1", "sRuleId": "gn_1", "sType": "gn", "aColor": null, "sMessage": "Accord de genre erroné.", "aSuggestions": ["belle"], "URL": ""}], "lSpellingErrors": [{"i": 3, "sType": "WORD", "sValue": "chatt", "nStart": 11, "nEnd": 16}]}
]}
"##;

    #[test]
    fn analyse_et_positions() {
        let paragraphes = vec![
            "Tout va bien.".to_string(),
            // L'emoji compte 1 point de code mais 2 unités UTF-16.
            "😀 Une beau chatt.".to_string(),
        ];
        let f = analyser(REPONSE, &paragraphes).unwrap();
        assert_eq!(f.len(), 2);
        assert_eq!((f[0].paragraphe, f[0].debut, f[0].fin), (1, 7, 11));
        assert_eq!(f[0].genre, GenreFaute::Grammaire);
        assert_eq!(f[0].suggestions, vec!["belle"]);
        assert_eq!(f[1].genre, GenreFaute::Orthographe);
        assert_eq!(f[1].message, "chatt");
        let utf16: Vec<u16> = paragraphes[1].encode_utf16().collect();
        assert_eq!(
            String::from_utf16(&utf16[f[1].debut..f[1].fin]).unwrap(),
            "chatt"
        );
    }

    #[test]
    fn paragraphes_sans_fin_de_ligne() {
        let t = preparer(&["a\nb".into(), "c\r".into()]);
        assert_eq!(t, "a b\nc ");
    }

    #[test]
    fn erreur_serveur() {
        assert!(analyser(r#"{"error": "Analysis aborted"}"#, &[]).is_err());
    }

    /// `SKRIVAGNER_GRAMMALECTE_URL=http://127.0.0.1:8080 cargo test -p skrivagner-core grammalecte -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn serveur_reel() {
        let url = std::env::var("SKRIVAGNER_GRAMMALECTE_URL").expect("SKRIVAGNER_GRAMMALECTE_URL");
        let g = Grammalecte::nouveau(&url).unwrap();
        g.sonder().await.unwrap();
        let p = vec![
            "Il est parti\u{202F}! Elle disait\u{00A0}: «\u{00A0}viens\u{00A0}».".to_string(),
            "Les chat sont noirs. Il mangeat une pomne.".to_string(),
        ];
        let fautes = g.verifier(&p).await.unwrap();
        println!("{fautes:#?}");
        assert!(
            fautes.iter().all(|f| f.paragraphe == 1),
            "typographie correcte signalée à tort"
        );
        assert!(fautes.iter().any(|f| f.genre == GenreFaute::Orthographe));
    }

    /// Les noms des fiches ne sont pas signalés, mais une vraie coquille l'est toujours.
    #[tokio::test]
    #[ignore]
    async fn noms_ignores() {
        let url = std::env::var("SKRIVAGNER_GRAMMALECTE_URL").expect("SKRIVAGNER_GRAMMALECTE_URL");
        let p = vec!["Soazig et Okafor quittèrent Kêr-Is sans instrumetns.".to_string()];
        let brut = Grammalecte::nouveau(&url)
            .unwrap()
            .verifier(&p)
            .await
            .unwrap();
        assert!(brut.iter().any(|f| f.message.contains("Soazig")));
        let fautes = Grammalecte::nouveau(&url)
            .unwrap()
            .ignorer(["Soazig", "okafor", "Kêr-Is"].map(String::from))
            .verifier(&p)
            .await
            .unwrap();
        let mots: Vec<&str> = fautes.iter().map(|f| f.message.as_str()).collect();
        assert_eq!(mots, ["Mot inconnu : « instrumetns »"], "{mots:?}");
    }

    /// Lance le serveur depuis son dossier d'installation, attend qu'il réponde,
    /// puis vérifie qu'à l'arrêt aucun processus du groupe ne survit.
    /// `SKRIVAGNER_GRAMMALECTE_DOSSIER=~/.local/share/grammalecte cargo test -p skrivagner-core lancement -- --ignored`
    #[cfg(unix)]
    #[tokio::test]
    #[ignore]
    async fn lancement_et_arret() {
        let dossier = std::env::var("SKRIVAGNER_GRAMMALECTE_DOSSIER")
            .expect("SKRIVAGNER_GRAMMALECTE_DOSSIER");
        let port = 18_473;
        let serveur = Serveur::lancer(Path::new(&dossier), port).unwrap();
        let groupe = serveur.pid() as i32;
        let g = Grammalecte::nouveau(&format!("http://127.0.0.1:{port}")).unwrap();
        let mut pret = false;
        for _ in 0..60 {
            if g.sonder().await.is_ok() {
                pret = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        assert!(pret, "le serveur n'a pas démarré");
        // Une analyse fait naître les processus d'analyse.
        g.verifier(&["Les chat dorment.".to_string()])
            .await
            .unwrap();
        drop(serveur);
        std::thread::sleep(std::time::Duration::from_millis(500));
        // SAFETY: signal 0 = simple test d'existence du groupe.
        let vivant = unsafe { libc::kill(-groupe, 0) } == 0;
        assert!(!vivant, "des processus Grammalecte ont survécu à l'arrêt");
    }
}
