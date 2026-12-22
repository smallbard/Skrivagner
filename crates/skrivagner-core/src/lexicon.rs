//! Synonymes, par le thésaurus et le lemmatiseur de Grammalecte (licence GPL 3).
//!
//! Le serveur HTTP de Grammalecte n'expose ni l'un ni l'autre : on lance donc un petit
//! script Python (`lexicon.py`) qui charge les modules de Grammalecte depuis son dossier
//! d'installation et répond à une requête JSON par ligne. Le processus est lancé à la
//! première demande, relancé s'il est mort, et arrêté quand le [`Lexicon`] est abandonné.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Script du pont, embarqué dans l'exécutable.
const SCRIPT: &str = include_str!("lexicon.py");

/// Délai maximal d'une réponse (chargement de Grammalecte compris, à la première demande).
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Synonyms {
    pub word: String,
    pub lemmas: Vec<String>,
    pub groups: Vec<SynonymGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SynonymGroup {
    /// Mot ou lemme dont viennent ces synonymes.
    pub lemma: String,
    /// Catégorie grammaticale donnée par le thésaurus (« Verbe », « Adjectif Nom »…).
    pub category: String,
    pub words: Vec<String>,
}

/// Réponse du script : des synonymes ou une erreur.
#[derive(Deserialize)]
#[serde(untagged)]
enum Reply {
    Error { error: String },
    Synonyms(Synonyms),
}

pub struct Lexicon {
    folder: PathBuf,
    process: Mutex<Option<Process>>,
}

impl Lexicon {
    /// `folder` : dossier d'installation de Grammalecte (celui qui contient le paquet
    /// `grammalecte`). Rien n'est lancé avant la première demande.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            process: Mutex::new(None),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Synonymes du mot et de ses lemmes. Bloquant : jusqu'à [`TIMEOUT`].
    pub fn synonyms(&self, word: &str) -> Result<Synonyms> {
        let word = word.trim();
        if word.is_empty() {
            return Ok(Synonyms {
                word: String::new(),
                lemmas: Vec::new(),
                groups: Vec::new(),
            });
        }
        let mut guard = self
            .process
            .lock()
            .map_err(|_| Error::Invalid("synonymes : état verrouillé".into()))?;
        if guard.as_mut().is_none_or(|p| !p.alive()) {
            *guard = Some(Process::launch(&self.folder)?);
        }
        let process = guard.as_mut().expect("processus lancé juste au-dessus");
        match process.ask(word) {
            Ok(reply) => match reply {
                Reply::Synonyms(s) => Ok(s),
                Reply::Error { error } => Err(Error::Invalid(format!("synonymes : {error}"))),
            },
            Err(e) => {
                // Processus bloqué ou mort : on l'arrête, il sera relancé à la prochaine demande.
                guard.take();
                Err(e)
            }
        }
    }
}

/// Processus Python du pont, dans son propre groupe ; arrêté au `Drop`.
struct Process {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Process {
    fn launch(folder: &Path) -> Result<Self> {
        if !folder.join("grammalecte").is_dir() {
            return Err(Error::Invalid(format!(
                "Grammalecte introuvable dans « {} » (dossier « grammalecte » absent)",
                folder.display()
            )));
        }
        let mut c = Command::new(if cfg!(windows) { "python" } else { "python3" });
        // `-I` : mode isolé (ni variables PYTHON*, ni dossier courant dans le chemin).
        // Le script est passé par `-c` : aucun fichier temporaire à écrire ni à nettoyer.
        c.arg("-I")
            .arg("-c")
            .arg(SCRIPT)
            .arg(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut c, 0);
        let mut child = c
            .spawn()
            .map_err(|e| Error::Invalid(format!("impossible de lancer Python : {e}")))?;
        let stdin = child.stdin.take().expect("entrée standard redirigée");
        let stdout = child.stdout.take().expect("sortie standard redirigée");
        // Un fil lit les réponses, pour pouvoir les attendre avec un délai.
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            stdin,
            lines,
        })
    }

    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn ask(&mut self, word: &str) -> Result<Reply> {
        let request = serde_json::json!({ "word": word }).to_string();
        writeln!(self.stdin, "{request}")
            .and_then(|()| self.stdin.flush())
            .map_err(|e| {
                Error::Invalid(format!(
                    "synonymes : le processus Python ne répond plus ({e})"
                ))
            })?;
        let line = self.lines.recv_timeout(TIMEOUT).map_err(|e| match e {
            RecvTimeoutError::Timeout => {
                Error::Invalid("synonymes : Grammalecte n'a pas répondu à temps".into())
            }
            RecvTimeoutError::Disconnected => {
                Error::Invalid("synonymes : le processus Python s'est arrêté".into())
            }
        })?;
        serde_json::from_str(&line)
            .map_err(|e| Error::Invalid(format!("synonymes : réponse illisible ({e})")))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // Déjà terminé et récupéré : son identifiant a pu être réattribué.
        if !self.alive() {
            return;
        }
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

    /// Faux paquet `grammalecte` réduit aux deux modules utilisés par le script.
    fn fake_grammalecte() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let pkg = dir.path().join("grammalecte");
        let files = [
            ("__init__.py", ""),
            ("fr/__init__.py", ""),
            (
                "fr/thesaurus.py",
                r#"
_dThesaurus = {
    "manger": [["(Verbe)", ["dévorer", "avaler", "manger"]]],
    "repas": [["(Nom)", ["festin", "dîner"]]],
}
def getSyns(sWord):
    if sWord in _dThesaurus:
        return _dThesaurus[sWord]
    if sWord[0:1].isupper() and sWord.lower() in _dThesaurus:
        return _dThesaurus[sWord.lower()]
    return []
"#,
            ),
            ("graphspell/__init__.py", ""),
            (
                "graphspell/spellchecker.py",
                r#"
class SpellChecker:
    def __init__(self, sLangCode):
        assert sLangCode == "fr"
    def getLemma(self, sWord):
        if sWord == "boum":
            raise RuntimeError("panne simulée")
        return {"mangeait": {"manger"}, "Repas": {"repas"}}.get(sWord, set())
"#,
            ),
        ];
        for (path, content) in files {
            let path = pkg.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        dir
    }

    #[test]
    fn script_with_fake_grammalecte() {
        let dir = fake_grammalecte();
        let lexicon = Lexicon::new(dir.path());

        let s = lexicon.synonyms("mangeait").unwrap();
        assert_eq!(s.word, "mangeait");
        assert_eq!(s.lemmas, ["manger"]);
        assert_eq!(
            s.groups,
            [SynonymGroup {
                lemma: "manger".into(),
                category: "Verbe".into(),
                // Le mot lui-même est retiré de ses synonymes.
                words: vec!["dévorer".into(), "avaler".into()],
            }]
        );

        // Le mot et son lemme donnent le même groupe : une seule fois.
        let s = lexicon.synonyms("Repas").unwrap();
        assert_eq!(s.groups.len(), 1);
        assert_eq!(s.groups[0].lemma, "repas");
        assert_eq!(s.groups[0].category, "Nom");

        // Une erreur du script ne l'arrête pas.
        let e = lexicon.synonyms("boum").unwrap_err().to_string();
        assert!(e.contains("panne simulée"), "{e}");
        assert!(lexicon.synonyms("inconnu").unwrap().groups.is_empty());

        // Processus tué de l'extérieur : il est relancé.
        let pid = {
            let mut guard = lexicon.process.lock().unwrap();
            let p = guard.as_mut().unwrap();
            p.child.kill().unwrap();
            p.child.wait().unwrap();
            p.child.id()
        };
        assert_eq!(lexicon.synonyms("mangeait").unwrap().lemmas, ["manger"]);
        assert_ne!(
            lexicon.process.lock().unwrap().as_ref().unwrap().child.id(),
            pid
        );
    }

    #[test]
    fn missing_folder() {
        let dir = tempfile::tempdir().unwrap();
        let e = Lexicon::new(dir.path()).synonyms("chat").unwrap_err();
        assert!(e.to_string().contains("Grammalecte introuvable"), "{e}");
    }

    /// À l'abandon du `Lexicon`, le processus Python est arrêté.
    #[cfg(unix)]
    #[test]
    fn stopped_on_drop() {
        let dir = fake_grammalecte();
        let lexicon = Lexicon::new(dir.path());
        lexicon.synonyms("repas").unwrap();
        let group = lexicon.process.lock().unwrap().as_ref().unwrap().child.id() as i32;
        drop(lexicon);
        // SAFETY: signal 0 = simple test d'existence du groupe.
        let alive = unsafe { libc::kill(-group, 0) } == 0;
        assert!(!alive, "le processus Python a survécu");
    }

    /// `SKRIVAGNER_GRAMMALECTE_DIR=~/.local/share/grammalecte cargo test -p skrivagner-core lexicon -- --ignored`
    #[test]
    #[ignore]
    fn real_grammalecte() {
        let folder =
            std::env::var("SKRIVAGNER_GRAMMALECTE_DIR").expect("SKRIVAGNER_GRAMMALECTE_DIR");
        let lexicon = Lexicon::new(folder);
        let s = lexicon.synonyms("mangeait").unwrap();
        println!("{}", serde_json::to_string(&s).unwrap());
        assert_eq!(s.lemmas, ["manger"]);
        let verb = s.groups.iter().find(|g| g.category == "Verbe").unwrap();
        assert_eq!(verb.lemma, "manger");
        assert!(verb.words.iter().any(|w| w == "dévorer"), "{verb:?}");
        let s = lexicon.synonyms("Maison").unwrap();
        assert!(
            s.groups
                .iter()
                .any(|g| g.words.iter().any(|w| w == "demeure"))
        );
    }
}
