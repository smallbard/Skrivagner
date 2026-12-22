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

use super::model::{Block, Book, Segment};
use crate::error::{Error, Result};

/// Polices essayées dans l'ordre ; Libertinus Serif est embarquée dans
/// l'application et sert de repli sur tous les systèmes.
const FONTS: &str =
    r#"("Liberation Serif", "Noto Serif", "Times New Roman", "Georgia", "Libertinus Serif")"#;

const PREAMBLE: &str = r#"#set page(
  width: 14.8cm,
  height: 21cm,
  margin: (inside: 2cm, outside: 1.6cm, top: 1.8cm, bottom: 2.2cm),
  numbering: none,
)
#set text(lang: "fr", region: "FR", font: FONTS, size: 10.5pt, hyphenate: true)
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
#let separator = block(width: 100%, above: 1.2em, below: 1.2em, align(center, "* * *"))
"#;

/// Chaîne littérale typst.
fn string_literal(text: &str) -> String {
    let mut output = String::with_capacity(text.len() + 2);
    output.push('"');
    for c in text.chars() {
        match c {
            '\\' => output.push_str("\\\\"),
            '"' => output.push_str("\\\""),
            '\n' => output.push_str("\\n"),
            '\r' => {}
            '\t' => output.push_str("\\t"),
            c => output.push(c),
        }
    }
    output.push('"');
    output
}

/// Expression de contenu typst pour une suite de segments.
fn content(segs: &[Segment]) -> String {
    let mut output = String::new();
    for s in segs {
        if s.is_line_break() {
            output.push_str("#linebreak()");
            continue;
        }
        let c = string_literal(&s.text);
        match (s.italic, s.bold) {
            (true, true) => write!(output, "#strong(emph({c}))"),
            (false, true) => write!(output, "#strong({c})"),
            (true, false) => write!(output, "#emph({c})"),
            (false, false) => write!(output, "#({c})"),
        }
        .expect("écriture dans une String");
    }
    output
}

/// Source typst complète du roman.
pub(crate) fn source(book: &Book) -> String {
    let mut t = PREAMBLE.replace("FONTS", FONTS);
    let title = string_literal(&book.title);
    let author = string_literal(book.author.trim());
    let _ = writeln!(t, "#set document(title: {title}, author: {author})");

    // Page de titre, sans numéro.
    let _ = writeln!(
        t,
        "#align(center)[#v(28%)#text(size: 2em, {title})#v(1.5em)#text(size: 1.2em, {author})]"
    );

    // Corps du roman, paginé à partir de la page suivante.
    t.push_str("#set page(numbering: \"1\")\n");
    t.push_str("#counter(page).update(1)\n");
    for chapter in &book.chapters {
        let _ = writeln!(
            t,
            "\n#heading(level: 1, {})\n",
            string_literal(&chapter.title)
        );
        // Pas d'alinéa après un titre, un séparateur ou une citation.
        let mut indented = false;
        for block in &chapter.blocks {
            match block {
                Block::Paragraph(s) if indented => {
                    t.push_str(&content(s));
                    t.push_str("\n\n");
                }
                Block::Paragraph(s) => {
                    let _ = writeln!(t, "#par(first-line-indent: 0pt)[{}]\n", content(s));
                    indented = true;
                }
                Block::Separator => {
                    t.push_str("#separator\n\n");
                    indented = false;
                }
                Block::Heading { level, segments } => {
                    let _ = writeln!(
                        t,
                        "#heading(level: {}, outlined: false, bookmarked: false)[{}]\n",
                        (*level).clamp(2, 3),
                        content(segments)
                    );
                    indented = false;
                }
                Block::Quote(paragraphs) => {
                    t.push_str("#pad(left: 1.5em, right: 1.5em, block(above: 1em, below: 1em)[#set par(first-line-indent: 0pt)\n");
                    for s in paragraphs {
                        t.push_str(&content(s));
                        t.push_str("\n\n");
                    }
                    t.push_str("])\n\n");
                    indented = false;
                }
            }
        }
    }
    t
}

pub(crate) fn generate(book: &Book) -> Result<Vec<u8>> {
    let engine = TypstEngine::builder()
        .main_file(("novel.typ", source(book)))
        .search_fonts_with(
            TypstKitFontOptions::default()
                .include_system_fonts(true)
                .include_embedded_fonts(true),
        )
        .build();
    let document: PagedDocument = engine
        .compile()
        .output
        .map_err(|e| Error::Invalid(format!("mise en page PDF impossible : {e}")))?;
    typst_pdf::pdf(&document, &Default::default()).map_err(|diagnostics| {
        let messages: Vec<String> = diagnostics.iter().map(|d| d.message.to_string()).collect();
        Error::Invalid(format!("export PDF impossible : {}", messages.join(" ; ")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaped_strings() {
        assert_eq!(string_literal("a\"b\\c#[d]"), "\"a\\\"b\\\\c#[d]\"");
        assert_eq!(string_literal("l’été\u{202F}!"), "\"l’été\u{202F}!\"");
    }
}
