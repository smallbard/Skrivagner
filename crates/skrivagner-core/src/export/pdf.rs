//! Export PDF par typst, utilisé comme bibliothèque : césure française,
//! justification et mise en page au format roman (14,8 × 21 cm).
//!
//! Le roman est traduit en source typst où tout le texte de l'auteur est
//! placé dans des chaînes littérales (`#("…")`) : aucun caractère du roman ne
//! peut ainsi être interprété comme du balisage.

use std::fmt::Write as _;

use typst_as_lib::TypstEngine;
use typst_as_lib::typst_kit_options::TypstKitFontOptions;
use typst_layout::PagedDocument;

use super::modele::{Bloc, Livre, Segment};
use crate::erreur::{Erreur, Resultat};

/// Polices essayées dans l'ordre ; Libertinus Serif est embarquée dans
/// l'application et sert de repli sur tous les systèmes.
const POLICES: &str =
    r#"("Liberation Serif", "Noto Serif", "Times New Roman", "Georgia", "Libertinus Serif")"#;

const PREAMBULE: &str = r#"#set page(
  width: 14.8cm,
  height: 21cm,
  margin: (inside: 2cm, outside: 1.6cm, top: 1.8cm, bottom: 2.2cm),
  numbering: none,
)
#set text(lang: "fr", region: "FR", font: POLICES, size: 10.5pt, hyphenate: true)
#set par(justify: true, leading: 0.6em, spacing: 0.6em, first-line-indent: (amount: 1.2em, all: true))
#show heading: set text(weight: "regular")
#show heading.where(level: 1): it => {
  pagebreak(weak: true)
  v(18%)
  align(center, text(size: 1.6em, it.body))
  v(2.5em)
}
#show heading.where(level: 2): it => align(center, block(above: 1.6em, below: 1.2em, text(weight: "bold", it.body)))
#show heading.where(level: 3): it => align(center, block(above: 1.4em, below: 1em, text(style: "italic", it.body)))
#let separateur = block(width: 100%, above: 1.2em, below: 1.2em, align(center, "* * *"))
"#;

/// Chaîne littérale typst.
fn chaine(texte: &str) -> String {
    let mut sortie = String::with_capacity(texte.len() + 2);
    sortie.push('"');
    for c in texte.chars() {
        match c {
            '\\' => sortie.push_str("\\\\"),
            '"' => sortie.push_str("\\\""),
            '\n' => sortie.push_str("\\n"),
            '\r' => {}
            '\t' => sortie.push_str("\\t"),
            c => sortie.push(c),
        }
    }
    sortie.push('"');
    sortie
}

/// Expression de contenu typst pour une suite de segments.
fn contenu(segs: &[Segment]) -> String {
    let mut sortie = String::new();
    for s in segs {
        if s.est_saut_de_ligne() {
            sortie.push_str("#linebreak()");
            continue;
        }
        let c = chaine(&s.texte);
        match (s.italique, s.gras) {
            (true, true) => write!(sortie, "#strong(emph({c}))"),
            (false, true) => write!(sortie, "#strong({c})"),
            (true, false) => write!(sortie, "#emph({c})"),
            (false, false) => write!(sortie, "#({c})"),
        }
        .expect("écriture dans une String");
    }
    sortie
}

/// Source typst complète du roman.
pub(crate) fn source(livre: &Livre) -> String {
    let mut t = PREAMBULE.replace("POLICES", POLICES);
    let titre = chaine(&livre.titre);
    let auteur = chaine(livre.auteur.trim());
    let _ = writeln!(t, "#set document(title: {titre}, author: {auteur})");

    // Page de titre, sans numéro.
    let _ = writeln!(
        t,
        "#align(center)[#v(28%)#text(size: 2em, {titre})#v(1.5em)#text(size: 1.2em, {auteur})]"
    );

    // Corps du roman, paginé à partir de la page suivante.
    t.push_str("#set page(numbering: \"1\")\n");
    t.push_str("#counter(page).update(1)\n");
    for chapitre in &livre.chapitres {
        let _ = writeln!(t, "\n#heading(level: 1, {})\n", chaine(&chapitre.titre));
        // Pas d'alinéa après un titre, un séparateur ou une citation.
        let mut alinea = false;
        for bloc in &chapitre.blocs {
            match bloc {
                Bloc::Paragraphe(s) if alinea => {
                    t.push_str(&contenu(s));
                    t.push_str("\n\n");
                }
                Bloc::Paragraphe(s) => {
                    let _ = writeln!(t, "#par(first-line-indent: 0pt)[{}]\n", contenu(s));
                    alinea = true;
                }
                Bloc::Separateur => {
                    t.push_str("#separateur\n\n");
                    alinea = false;
                }
                Bloc::Titre { niveau, segments } => {
                    let _ = writeln!(
                        t,
                        "#heading(level: {}, outlined: false, bookmarked: false)[{}]\n",
                        (*niveau).clamp(2, 3),
                        contenu(segments)
                    );
                    alinea = false;
                }
                Bloc::Citation(paragraphes) => {
                    t.push_str("#pad(left: 1.5em, right: 1.5em, block(above: 1em, below: 1em)[#set par(first-line-indent: 0pt)\n");
                    for s in paragraphes {
                        t.push_str(&contenu(s));
                        t.push_str("\n\n");
                    }
                    t.push_str("])\n\n");
                    alinea = false;
                }
            }
        }
    }
    t
}

pub(crate) fn generer(livre: &Livre) -> Resultat<Vec<u8>> {
    let moteur = TypstEngine::builder()
        .main_file(("roman.typ", source(livre)))
        .search_fonts_with(
            TypstKitFontOptions::default()
                .include_system_fonts(true)
                .include_embedded_fonts(true),
        )
        .build();
    let document: PagedDocument = moteur
        .compile()
        .output
        .map_err(|e| Erreur::Invalide(format!("mise en page PDF impossible : {e}")))?;
    typst_pdf::pdf(&document, &Default::default()).map_err(|diagnostics| {
        let messages: Vec<String> = diagnostics.iter().map(|d| d.message.to_string()).collect();
        Erreur::Invalide(format!("export PDF impossible : {}", messages.join(" ; ")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaines_echappees() {
        assert_eq!(chaine("a\"b\\c#[d]"), "\"a\\\"b\\\\c#[d]\"");
        assert_eq!(chaine("l’été\u{202F}!"), "\"l’été\u{202F}!\"");
    }
}
