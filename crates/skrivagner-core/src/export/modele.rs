//! Représentation intermédiaire commune à tous les formats d'export.
//!
//! Le texte Markdown des scènes est analysé une seule fois (avec
//! `pulldown-cmark`) en une suite de [`Bloc`]s que chaque format traduit
//! ensuite dans sa propre syntaxe.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::erreur::Resultat;
use crate::projet::Projet;
use crate::stats::{self, Statistiques};

/// Un morceau de texte homogène (même style d'un bout à l'autre).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Segment {
    pub texte: String,
    pub italique: bool,
    pub gras: bool,
}

impl Segment {
    /// Le segment représente-t-il un saut de ligne forcé ?
    pub fn est_saut_de_ligne(&self) -> bool {
        self.texte == "\n"
    }
}

/// Bloc de texte, unité commune à tous les formats.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Bloc {
    Paragraphe(Vec<Segment>),
    /// Séparateur de scène (« * * * »).
    Separateur,
    /// Intertitre interne à une scène (`##` → 2, `###` → 3…).
    Titre {
        niveau: u8,
        segments: Vec<Segment>,
    },
    /// Citation : une suite de paragraphes.
    Citation(Vec<Vec<Segment>>),
}

#[derive(Debug, Clone)]
pub(crate) struct ChapitreExport {
    pub titre: String,
    pub blocs: Vec<Bloc>,
}

/// Le roman prêt à être exporté.
#[derive(Debug, Clone)]
pub(crate) struct Livre {
    pub titre: String,
    pub auteur: String,
    pub chapitres: Vec<ChapitreExport>,
    pub statistiques: Statistiques,
}

impl Livre {
    /// Lit les scènes du projet dans l'ordre du manifeste.
    pub fn depuis_projet(projet: &Projet) -> Resultat<Self> {
        let m = &projet.manifeste;
        let mut statistiques = Statistiques::default();
        let mut chapitres = Vec::with_capacity(m.chapitres.len());
        for chapitre in &m.chapitres {
            let mut blocs = Vec::new();
            for id in &chapitre.scenes {
                let scene = projet.lire_scene(id)?;
                statistiques = statistiques + stats::compter(&scene.texte);
                let blocs_scene = analyser(&scene.texte);
                if blocs_scene.is_empty() {
                    continue;
                }
                if !blocs.is_empty() {
                    blocs.push(Bloc::Separateur);
                }
                blocs.extend(blocs_scene);
            }
            chapitres.push(ChapitreExport {
                titre: chapitre.titre.clone(),
                blocs: nettoyer_separateurs(blocs),
            });
        }
        Ok(Self {
            titre: m.titre.clone(),
            auteur: m.auteur.clone(),
            chapitres,
            statistiques,
        })
    }
}

/// Supprime les séparateurs en tête, en fin ou redoublés.
fn nettoyer_separateurs(blocs: Vec<Bloc>) -> Vec<Bloc> {
    let mut sortie: Vec<Bloc> = Vec::with_capacity(blocs.len());
    for bloc in blocs {
        if bloc == Bloc::Separateur && matches!(sortie.last(), None | Some(Bloc::Separateur)) {
            continue;
        }
        sortie.push(bloc);
    }
    if sortie.last() == Some(&Bloc::Separateur) {
        sortie.pop();
    }
    sortie
}

/// Une ligne ne contenant qu'un séparateur (`***`, `---`, `* * *`, `___`).
fn est_ligne_separateur(ligne: &str) -> bool {
    let l = ligne.trim();
    let Some(c) = l.chars().next() else {
        return false;
    };
    matches!(c, '*' | '-' | '_')
        && l.chars().filter(|&x| x == c).count() >= 3
        && l.chars().all(|x| x == c || x == ' ' || x == '\t')
}

/// Entoure les séparateurs de lignes vides : sans cela, `---` placé juste
/// sous un paragraphe en ferait un titre (syntaxe « setext »).
fn preparer(markdown: &str) -> String {
    let mut sortie = String::with_capacity(markdown.len() + 16);
    for ligne in markdown.lines() {
        if est_ligne_separateur(ligne) {
            sortie.push_str("\n***\n\n");
        } else {
            sortie.push_str(ligne);
            sortie.push('\n');
        }
    }
    sortie
}

/// Ajoute du texte au paragraphe courant en fusionnant les segments de même
/// style.
fn ajouter(segments: &mut Vec<Segment>, texte: &str, italique: bool, gras: bool) {
    if texte.is_empty() {
        return;
    }
    if let Some(dernier) = segments.last_mut()
        && dernier.italique == italique
        && dernier.gras == gras
        && !dernier.est_saut_de_ligne()
        && texte != "\n"
    {
        dernier.texte.push_str(texte);
        return;
    }
    segments.push(Segment {
        texte: texte.to_owned(),
        italique,
        gras,
    });
}

/// Retire les espaces ordinaires en début et fin de paragraphe (les espaces
/// insécables, elles, sont conservées).
fn rogner(mut segments: Vec<Segment>) -> Vec<Segment> {
    let ordinaire = |c: char| c == ' ' || c == '\t' || c == '\r';
    while let Some(s) = segments.first_mut() {
        let t = s.texte.trim_start_matches(ordinaire);
        if t.is_empty() {
            segments.remove(0);
        } else {
            s.texte = t.to_owned();
            break;
        }
    }
    while let Some(s) = segments.last_mut() {
        let t = s.texte.trim_end_matches(ordinaire);
        if t.is_empty() || s.est_saut_de_ligne() {
            segments.pop();
        } else {
            s.texte = t.to_owned();
            break;
        }
    }
    segments
}

/// Analyse le Markdown d'une scène.
pub(crate) fn analyser(markdown: &str) -> Vec<Bloc> {
    let source = preparer(markdown);
    let options = Options::ENABLE_STRIKETHROUGH;
    let mut blocs = Vec::new();
    let mut courant: Vec<Segment> = Vec::new();
    let mut citation: Option<Vec<Vec<Segment>>> = None;
    let mut profondeur_citation = 0usize;
    let mut titre: Option<u8> = None;
    let mut italique = 0usize;
    let mut gras = 0usize;

    // Termine le paragraphe courant et le range au bon endroit.
    let clore = |courant: &mut Vec<Segment>,
                 citation: &mut Option<Vec<Vec<Segment>>>,
                 blocs: &mut Vec<Bloc>| {
        let segments = rogner(std::mem::take(courant));
        if segments.is_empty() {
            return;
        }
        match citation {
            Some(c) => c.push(segments),
            None => blocs.push(Bloc::Paragraphe(segments)),
        }
    };

    for evenement in Parser::new_ext(&source, options) {
        match evenement {
            Event::Start(Tag::Emphasis) => italique += 1,
            Event::End(TagEnd::Emphasis) => italique = italique.saturating_sub(1),
            Event::Start(Tag::Strong) => gras += 1,
            Event::End(TagEnd::Strong) => gras = gras.saturating_sub(1),
            Event::Start(Tag::Heading { level, .. }) => {
                clore(&mut courant, &mut citation, &mut blocs);
                titre = Some((level as u8).max(2));
            }
            Event::End(TagEnd::Heading(_)) => {
                let segments = rogner(std::mem::take(&mut courant));
                if let Some(niveau) = titre.take()
                    && !segments.is_empty()
                {
                    blocs.push(Bloc::Titre { niveau, segments });
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                clore(&mut courant, &mut citation, &mut blocs);
                profondeur_citation += 1;
                citation.get_or_insert_with(Vec::new);
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                clore(&mut courant, &mut citation, &mut blocs);
                profondeur_citation = profondeur_citation.saturating_sub(1);
                if profondeur_citation == 0
                    && let Some(c) = citation.take()
                    && !c.is_empty()
                {
                    blocs.push(Bloc::Citation(c));
                }
            }
            Event::End(
                TagEnd::Paragraph | TagEnd::Item | TagEnd::CodeBlock | TagEnd::HtmlBlock,
            ) => clore(&mut courant, &mut citation, &mut blocs),
            Event::Rule => {
                clore(&mut courant, &mut citation, &mut blocs);
                blocs.push(Bloc::Separateur);
            }
            Event::Text(t) | Event::Code(t) | Event::InlineHtml(t) | Event::Html(t) => {
                ajouter(&mut courant, &t, italique > 0, gras > 0)
            }
            Event::SoftBreak => ajouter(&mut courant, " ", italique > 0, gras > 0),
            Event::HardBreak => ajouter(&mut courant, "\n", italique > 0, gras > 0),
            _ => {}
        }
    }
    clore(&mut courant, &mut citation, &mut blocs);
    nettoyer_separateurs(blocs)
}

/// Formate un nombre à la française : espace fine insécable entre les milliers.
pub(crate) fn nombre_fr(n: usize) -> String {
    let chiffres = n.to_string();
    let mut sortie = String::new();
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i).is_multiple_of(3) {
            sortie.push('\u{202F}');
        }
        sortie.push(c);
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(texte: &str, italique: bool, gras: bool) -> Segment {
        Segment {
            texte: texte.into(),
            italique,
            gras,
        }
    }

    #[test]
    fn analyse_styles_et_separateurs() {
        let blocs = analyser(
            "Il dit\u{00A0}: «\u{00A0}*Non*\u{00A0}!\u{00A0}»\nPuis **rien**.\n---\n## Ailleurs\n\n> Une citation\n\n***\n",
        );
        assert_eq!(
            blocs,
            vec![
                Bloc::Paragraphe(vec![
                    seg("Il dit\u{00A0}: «\u{00A0}", false, false),
                    seg("Non", true, false),
                    seg("\u{00A0}!\u{00A0}» Puis ", false, false),
                    seg("rien", false, true),
                    seg(".", false, false),
                ]),
                Bloc::Separateur,
                Bloc::Titre {
                    niveau: 2,
                    segments: vec![seg("Ailleurs", false, false)]
                },
                Bloc::Citation(vec![vec![seg("Une citation", false, false)]]),
            ]
        );
    }

    #[test]
    fn nombres_francais() {
        assert_eq!(nombre_fr(12), "12");
        assert_eq!(nombre_fr(1234567), "1\u{202F}234\u{202F}567");
    }
}
