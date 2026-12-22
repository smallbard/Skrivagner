//! Export en un seul fichier Markdown.

use super::model::{Block, Book, Segment};

/// Échappe les caractères qui seraient interprétés comme du balisage.
fn escape(text: &str, line_start: bool) -> String {
    let mut output = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '<') {
            output.push('\\');
        }
        output.push(c);
    }
    if line_start {
        // Chiffres suivis de `.` ou `)` : début de liste numérotée.
        let digits = output.len()
            - output
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .len();
        if output.starts_with(['#', '>', '-', '+', '=', '|']) {
            output.insert(0, '\\');
        } else if digits > 0 && output[digits..].starts_with(['.', ')']) {
            output.insert(digits, '\\');
        }
    }
    output
}

/// Écrit des segments stylés ; les espaces en bord de segment sont sorties
/// des marques d'emphase pour rester valides.
fn segments(segs: &[Segment]) -> String {
    let mut output = String::new();
    let mut line_start = true;
    for s in segs {
        if s.is_line_break() {
            output.push_str("\\\n");
            line_start = true;
            continue;
        }
        let marker = match (s.italic, s.bold) {
            (true, true) => "***",
            (false, true) => "**",
            (true, false) => "*",
            (false, false) => "",
        };
        let core = s.text.trim_matches(' ');
        if marker.is_empty() || core.is_empty() {
            output.push_str(&escape(&s.text, line_start));
        } else {
            let before = &s.text[..s.text.len() - s.text.trim_start_matches(' ').len()];
            let after = &s.text[s.text.trim_end_matches(' ').len()..];
            output.push_str(before);
            output.push_str(marker);
            output.push_str(&escape(core, false));
            output.push_str(marker);
            output.push_str(after);
        }
        line_start = false;
    }
    output
}

pub(crate) fn generate(book: &Book) -> String {
    let mut md = format!("# {}\n\n", escape(&book.title, false));
    if !book.author.trim().is_empty() {
        md.push_str(&format!("*{}*\n\n", escape(book.author.trim(), false)));
    }
    for chapter in &book.chapters {
        md.push_str(&format!("## {}\n\n", escape(&chapter.title, false)));
        for block in &chapter.blocks {
            match block {
                Block::Paragraph(s) => {
                    md.push_str(&segments(s));
                    md.push_str("\n\n");
                }
                Block::Separator => md.push_str("* * *\n\n"),
                Block::Heading { level, segments: s } => {
                    let hashes = "#".repeat((*level as usize + 1).min(6));
                    md.push_str(&format!("{hashes} {}\n\n", segments(s)));
                }
                Block::Quote(paragraphs) => {
                    for (i, p) in paragraphs.iter().enumerate() {
                        if i > 0 {
                            md.push_str(">\n");
                        }
                        for line in segments(p).lines() {
                            md.push_str("> ");
                            md.push_str(line);
                            md.push('\n');
                        }
                    }
                    md.push('\n');
                }
            }
        }
    }
    md.truncate(md.trim_end().len());
    md.push('\n');
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping() {
        assert_eq!(escape("a*b_c", false), "a\\*b\\_c");
        assert_eq!(escape("# x", true), "\\# x");
        assert_eq!(escape("1984. Année", true), "1984\\. Année");
        assert_eq!(escape("1984 fut", true), "1984 fut");
        assert_eq!(escape("- Oui", true), "\\- Oui");
    }
}
