//! Représentation intermédiaire commune à tous les formats d'export.
//!
//! Le texte Markdown des scènes est analysé une seule fois (avec
//! `pulldown-cmark`) en une suite de [`Block`]s que chaque format traduit
//! ensuite dans sa propre syntaxe.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::error::Result;
use crate::project::Project;
use crate::stats::{self, Stats};

/// Un morceau de texte homogène (même style d'un bout à l'autre).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Segment {
    pub text: String,
    pub italic: bool,
    pub bold: bool,
}

impl Segment {
    /// Le segment représente-t-il un saut de ligne forcé ?
    pub fn is_line_break(&self) -> bool {
        self.text == "\n"
    }
}

/// Bloc de texte, unité commune à tous les formats.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Block {
    Paragraph(Vec<Segment>),
    /// Séparateur de scène (« * * * »).
    Separator,
    /// Intertitre interne à une scène (`##` → 2, `###` → 3…).
    Heading {
        level: u8,
        segments: Vec<Segment>,
    },
    /// Citation : une suite de paragraphes.
    Quote(Vec<Vec<Segment>>),
}

#[derive(Debug, Clone)]
pub(crate) struct ExportChapter {
    pub title: String,
    pub blocks: Vec<Block>,
}

/// Le roman prêt à être exporté.
#[derive(Debug, Clone)]
pub(crate) struct Book {
    pub title: String,
    pub author: String,
    pub chapters: Vec<ExportChapter>,
    pub stats: Stats,
}

impl Book {
    /// Lit les scènes du projet dans l'ordre du manifeste.
    pub fn from_project(project: &Project) -> Result<Self> {
        let m = &project.manifest;
        let mut total = Stats::default();
        let mut chapters = Vec::with_capacity(m.chapters.len());
        for chapter in &m.chapters {
            let mut blocks = Vec::new();
            for id in &chapter.scenes {
                let scene = project.read_scene(id)?;
                total = total + stats::count(&scene.text);
                let scene_blocks = parse(&scene.text);
                if scene_blocks.is_empty() {
                    continue;
                }
                if !blocks.is_empty() {
                    blocks.push(Block::Separator);
                }
                blocks.extend(scene_blocks);
            }
            chapters.push(ExportChapter {
                title: chapter.title.clone(),
                blocks: clean_separators(blocks),
            });
        }
        Ok(Self {
            title: m.title.clone(),
            author: m.author.clone(),
            chapters,
            stats: total,
        })
    }
}

/// Supprime les séparateurs en tête, en fin ou redoublés.
fn clean_separators(blocks: Vec<Block>) -> Vec<Block> {
    let mut output: Vec<Block> = Vec::with_capacity(blocks.len());
    for block in blocks {
        if block == Block::Separator && matches!(output.last(), None | Some(Block::Separator)) {
            continue;
        }
        output.push(block);
    }
    if output.last() == Some(&Block::Separator) {
        output.pop();
    }
    output
}

/// Une ligne ne contenant qu'un séparateur (`***`, `---`, `* * *`, `___`).
fn is_separator_line(line: &str) -> bool {
    let l = line.trim();
    let Some(c) = l.chars().next() else {
        return false;
    };
    matches!(c, '*' | '-' | '_')
        && l.chars().filter(|&x| x == c).count() >= 3
        && l.chars().all(|x| x == c || x == ' ' || x == '\t')
}

/// Entoure les séparateurs de lignes vides : sans cela, `---` placé juste
/// sous un paragraphe en ferait un titre (syntaxe « setext »).
fn prepare(markdown: &str) -> String {
    let mut output = String::with_capacity(markdown.len() + 16);
    for line in markdown.lines() {
        if is_separator_line(line) {
            output.push_str("\n***\n\n");
        } else {
            output.push_str(line);
            output.push('\n');
        }
    }
    output
}

/// Ajoute du texte au paragraphe courant en fusionnant les segments de même
/// style.
fn push_text(segments: &mut Vec<Segment>, text: &str, italic: bool, bold: bool) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = segments.last_mut()
        && last.italic == italic
        && last.bold == bold
        && !last.is_line_break()
        && text != "\n"
    {
        last.text.push_str(text);
        return;
    }
    segments.push(Segment {
        text: text.to_owned(),
        italic,
        bold,
    });
}

/// Retire les espaces ordinaires en début et fin de paragraphe (les espaces
/// insécables, elles, sont conservées).
fn trim(mut segments: Vec<Segment>) -> Vec<Segment> {
    let ordinary = |c: char| c == ' ' || c == '\t' || c == '\r';
    while let Some(s) = segments.first_mut() {
        let t = s.text.trim_start_matches(ordinary);
        if t.is_empty() {
            segments.remove(0);
        } else {
            s.text = t.to_owned();
            break;
        }
    }
    while let Some(s) = segments.last_mut() {
        let t = s.text.trim_end_matches(ordinary);
        if t.is_empty() || s.is_line_break() {
            segments.pop();
        } else {
            s.text = t.to_owned();
            break;
        }
    }
    segments
}

/// Analyse le Markdown d'une scène.
pub(crate) fn parse(markdown: &str) -> Vec<Block> {
    let source = prepare(markdown);
    let options = Options::ENABLE_STRIKETHROUGH;
    let mut blocks = Vec::new();
    let mut current: Vec<Segment> = Vec::new();
    let mut quote: Option<Vec<Vec<Segment>>> = None;
    let mut quote_depth = 0usize;
    let mut heading: Option<u8> = None;
    let mut italic = 0usize;
    let mut bold = 0usize;

    // Termine le paragraphe courant et le range au bon endroit.
    let close = |current: &mut Vec<Segment>,
                 quote: &mut Option<Vec<Vec<Segment>>>,
                 blocks: &mut Vec<Block>| {
        let segments = trim(std::mem::take(current));
        if segments.is_empty() {
            return;
        }
        match quote {
            Some(q) => q.push(segments),
            None => blocks.push(Block::Paragraph(segments)),
        }
    };

    for event in Parser::new_ext(&source, options) {
        match event {
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic = italic.saturating_sub(1),
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold = bold.saturating_sub(1),
            Event::Start(Tag::Heading { level, .. }) => {
                close(&mut current, &mut quote, &mut blocks);
                heading = Some((level as u8).max(2));
            }
            Event::End(TagEnd::Heading(_)) => {
                let segments = trim(std::mem::take(&mut current));
                if let Some(level) = heading.take()
                    && !segments.is_empty()
                {
                    blocks.push(Block::Heading { level, segments });
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                close(&mut current, &mut quote, &mut blocks);
                quote_depth += 1;
                quote.get_or_insert_with(Vec::new);
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                close(&mut current, &mut quote, &mut blocks);
                quote_depth = quote_depth.saturating_sub(1);
                if quote_depth == 0
                    && let Some(q) = quote.take()
                    && !q.is_empty()
                {
                    blocks.push(Block::Quote(q));
                }
            }
            Event::End(
                TagEnd::Paragraph | TagEnd::Item | TagEnd::CodeBlock | TagEnd::HtmlBlock,
            ) => close(&mut current, &mut quote, &mut blocks),
            Event::Rule => {
                close(&mut current, &mut quote, &mut blocks);
                blocks.push(Block::Separator);
            }
            Event::Text(t) | Event::Code(t) | Event::InlineHtml(t) | Event::Html(t) => {
                push_text(&mut current, &t, italic > 0, bold > 0)
            }
            Event::SoftBreak => push_text(&mut current, " ", italic > 0, bold > 0),
            Event::HardBreak => push_text(&mut current, "\n", italic > 0, bold > 0),
            _ => {}
        }
    }
    close(&mut current, &mut quote, &mut blocks);
    clean_separators(blocks)
}

/// Formate un nombre à la française : espace fine insécable entre les milliers.
pub(crate) fn french_number(n: usize) -> String {
    let digits = n.to_string();
    let mut output = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            output.push('\u{202F}');
        }
        output.push(c);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(text: &str, italic: bool, bold: bool) -> Segment {
        Segment {
            text: text.into(),
            italic,
            bold,
        }
    }

    #[test]
    fn parse_styles_and_separators() {
        let blocks = parse(
            "Il dit\u{00A0}: «\u{00A0}*Non*\u{00A0}!\u{00A0}»\nPuis **rien**.\n---\n## Ailleurs\n\n> Une citation\n\n***\n",
        );
        assert_eq!(
            blocks,
            vec![
                Block::Paragraph(vec![
                    seg("Il dit\u{00A0}: «\u{00A0}", false, false),
                    seg("Non", true, false),
                    seg("\u{00A0}!\u{00A0}» Puis ", false, false),
                    seg("rien", false, true),
                    seg(".", false, false),
                ]),
                Block::Separator,
                Block::Heading {
                    level: 2,
                    segments: vec![seg("Ailleurs", false, false)]
                },
                Block::Quote(vec![vec![seg("Une citation", false, false)]]),
            ]
        );
    }

    #[test]
    fn french_numbers() {
        assert_eq!(french_number(12), "12");
        assert_eq!(french_number(1234567), "1\u{202F}234\u{202F}567");
    }
}
