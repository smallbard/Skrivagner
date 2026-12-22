//! Export EPUB 3 : une page XHTML par chapitre.

use epub_builder::{EpubBuilder, EpubContent, EpubVersion, ReferenceType, ZipLibrary};

use super::model::{Block, Book, Segment};
use crate::error::{Error, Result};

const STYLESHEET: &str = r#"body { margin: 0 5%; font-family: serif; line-height: 1.4; }
p { margin: 0; text-indent: 1.5em; text-align: justify; hyphens: auto; -epub-hyphens: auto; -webkit-hyphens: auto; }
p.first { text-indent: 0; }
h1 { font-weight: normal; font-size: 1.6em; text-align: center; margin: 3em 0 2em; page-break-before: always; break-before: page; }
h2, h3, h4 { font-weight: bold; font-size: 1.1em; text-align: center; margin: 1.5em 0 1em; }
p.separator { text-indent: 0; text-align: center; margin: 1em 0; }
blockquote { margin: 1em 2em; }
blockquote p { text-indent: 0; }
.book-title { margin-top: 30%; text-align: center; }
.book-title h1 { margin: 0 0 1em; page-break-before: auto; break-before: auto; font-size: 2em; }
.book-title p.author { text-indent: 0; text-align: center; font-size: 1.2em; }
"#;

/// Échappe le texte pour XHTML.
fn escape(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            // Caractères interdits en XML 1.0.
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => output.push(c),
        }
    }
    output
}

fn segments(segs: &[Segment]) -> String {
    let mut html = String::new();
    for s in segs {
        if s.is_line_break() {
            html.push_str("<br/>");
            continue;
        }
        let text = escape(&s.text);
        match (s.italic, s.bold) {
            (true, true) => html.push_str(&format!("<strong><em>{text}</em></strong>")),
            (false, true) => html.push_str(&format!("<strong>{text}</strong>")),
            (true, false) => html.push_str(&format!("<em>{text}</em>")),
            (false, false) => html.push_str(&text),
        }
    }
    html
}

fn page(title: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"fr\" lang=\"fr\">\n\
<head>\n<meta charset=\"UTF-8\"/>\n<title>{}</title>\n\
<link rel=\"stylesheet\" type=\"text/css\" href=\"stylesheet.css\"/>\n</head>\n\
<body>\n{body}</body>\n</html>\n",
        escape(title)
    )
}

fn chapter_xhtml(title: &str, blocks: &[Block]) -> String {
    let mut body = format!(
        "<section epub:type=\"chapter\">\n<h1>{}</h1>\n",
        escape(title)
    );
    let mut first = true;
    for block in blocks {
        match block {
            Block::Paragraph(s) => {
                let class = if first { " class=\"first\"" } else { "" };
                body.push_str(&format!("<p{class}>{}</p>\n", segments(s)));
                first = false;
            }
            Block::Separator => {
                body.push_str("<p class=\"separator\">* * *</p>\n");
                first = true;
            }
            Block::Heading { level, segments: s } => {
                let n = (*level).clamp(2, 4);
                body.push_str(&format!("<h{n}>{}</h{n}>\n", segments(s)));
                first = true;
            }
            Block::Quote(paragraphs) => {
                body.push_str("<blockquote>\n");
                for s in paragraphs {
                    body.push_str(&format!("<p>{}</p>\n", segments(s)));
                }
                body.push_str("</blockquote>\n");
                first = true;
            }
        }
    }
    body.push_str("</section>\n");
    page(title, &body)
}

fn epub_error(e: epub_builder::Error) -> Error {
    Error::Invalid(format!("export EPUB impossible : {e}"))
}

pub(crate) fn generate(book: &Book) -> Result<Vec<u8>> {
    let mut epub = EpubBuilder::new(ZipLibrary::new().map_err(epub_error)?).map_err(epub_error)?;
    epub.epub_version(EpubVersion::V30);
    epub.set_title(book.title.as_str());
    if !book.author.trim().is_empty() {
        epub.add_author(book.author.trim());
    }
    epub.set_languages(vec!["fr".into()]);
    epub.set_generator("Skrivagner");
    epub.set_toc_name("Table des matières");
    epub.stylesheet(STYLESHEET.as_bytes()).map_err(epub_error)?;

    let mut title_page = format!(
        "<section class=\"book-title\" epub:type=\"titlepage\">\n<h1>{}</h1>\n",
        escape(&book.title)
    );
    if !book.author.trim().is_empty() {
        title_page.push_str(&format!(
            "<p class=\"author\">{}</p>\n",
            escape(book.author.trim())
        ));
    }
    title_page.push_str("</section>\n");
    let title_page = page(&book.title, &title_page);
    epub.add_content(
        EpubContent::new("title.xhtml", title_page.as_bytes())
            .title(book.title.as_str())
            .reftype(ReferenceType::TitlePage),
    )
    .map_err(epub_error)?;
    epub.inline_toc();

    for (i, chapter) in book.chapters.iter().enumerate() {
        let xhtml = chapter_xhtml(&chapter.title, &chapter.blocks);
        let mut content = EpubContent::new(format!("chapter-{:03}.xhtml", i + 1), xhtml.as_bytes())
            .title(chapter.title.as_str());
        if i == 0 {
            content = content.reftype(ReferenceType::Text);
        }
        epub.add_content(content).map_err(epub_error)?;
    }

    let mut output = Vec::new();
    epub.generate(&mut output).map_err(epub_error)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xhtml_escaping() {
        assert_eq!(
            escape("<a & \"b\">\u{00A0}l'été"),
            "&lt;a &amp; &quot;b&quot;&gt;\u{00A0}l'été"
        );
    }
}
