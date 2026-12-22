//! Export DOCX : mise en page « roman » ou manuscrit aux normes éditoriales.
//!
//! Unités Word : les longueurs sont en vingtièmes de point (twips,
//! 567 ≈ 1 cm) et les tailles de police en demi-points.

use std::io::Cursor;

use docx_rs::{
    AlignmentType, BreakType, Docx, Footer, Header, LineSpacing, LineSpacingType, PageMargin,
    PageNum, Paragraph, Run, RunFonts, SpecialIndentType,
};

use super::model::{Block, Book, Segment, french_number};
use crate::error::{Error, Result};

/// Paramètres de mise en page propres à chaque variante.
struct Template {
    font: &'static str,
    /// Taille du texte courant, en demi-points.
    size: usize,
    /// Interligne (240 = simple, 480 = double).
    line_spacing: i32,
    /// Largeur et hauteur de page, en twips.
    page: (u32, u32),
    /// Marges (haut, extérieur, bas, intérieur), en twips.
    margins: (i32, i32, i32, i32),
    indent: i32,
    alignment: AlignmentType,
    manuscript: bool,
}

const NOVEL: Template = Template {
    font: "Georgia",
    size: 22,
    line_spacing: 276,
    // 14,8 × 21 cm (A5).
    page: (8391, 11906),
    margins: (1134, 964, 1247, 1134),
    indent: 340,
    alignment: AlignmentType::Both,
    manuscript: false,
};

const MANUSCRIPT: Template = Template {
    font: "Times New Roman",
    size: 24,
    line_spacing: 480,
    // A4, marges de 2,5 cm.
    page: (11906, 16838),
    margins: (1418, 1418, 1418, 1418),
    indent: 567,
    alignment: AlignmentType::Left,
    manuscript: true,
};

fn spacing(t: &Template, before: u32, after: u32) -> LineSpacing {
    LineSpacing::new()
        .line_rule(LineSpacingType::Auto)
        .line(t.line_spacing)
        .before(before)
        .after(after)
}

fn runs(mut p: Paragraph, segments: &[Segment], size: Option<usize>) -> Paragraph {
    for s in segments {
        if s.is_line_break() {
            p = p.add_run(Run::new().add_break(BreakType::TextWrapping));
            continue;
        }
        let mut r = Run::new().add_text(s.text.as_str());
        if s.italic {
            r = r.italic();
        }
        if s.bold {
            r = r.bold();
        }
        if let Some(sz) = size {
            r = r.size(sz);
        }
        p = p.add_run(r);
    }
    p
}

fn centered_text(t: &Template, text: &str, size: usize, before: u32, after: u32) -> Paragraph {
    Paragraph::new()
        .align(AlignmentType::Center)
        .line_spacing(spacing(t, before, after))
        .add_run(Run::new().add_text(text).size(size))
}

fn title_page(t: &Template, book: &Book, mut docx: Docx) -> Docx {
    let top = if t.manuscript { 3600 } else { 2800 };
    docx = docx.add_paragraph(centered_text(t, &book.title, t.size * 2, top, 480).keep_next(true));
    if !book.author.trim().is_empty() {
        docx = docx.add_paragraph(centered_text(t, book.author.trim(), t.size + 4, 240, 0));
    }
    if t.manuscript {
        let s = &book.stats;
        let counts = format!(
            "{} mots — {} signes espaces comprises ({} feuillets)",
            french_number(s.words),
            french_number(s.characters),
            format!("{:.1}", s.standard_pages).replace('.', ",")
        );
        docx = docx.add_paragraph(centered_text(t, &counts, t.size, 1440, 0));
    }
    docx
}

fn generate(book: &Book, t: &Template) -> Result<Vec<u8>> {
    let (top, outside, bottom, inside) = t.margins;
    let mut docx = Docx::new()
        .page_size(t.page.0, t.page.1)
        .page_margin(
            PageMargin::new()
                .top(top)
                .bottom(bottom)
                .left(inside)
                .right(outside)
                .header(708)
                .footer(567),
        )
        .default_fonts(
            RunFonts::new()
                .ascii(t.font)
                .hi_ansi(t.font)
                .cs(t.font)
                .east_asia(t.font),
        )
        .default_size(t.size)
        .default_line_spacing(spacing(t, 0, 0))
        .title_pg()
        .first_footer(Footer::new())
        .footer(
            Footer::new().add_paragraph(
                Paragraph::new()
                    .align(AlignmentType::Center)
                    .add_page_num(PageNum::new()),
            ),
        );
    if t.manuscript {
        let header = if book.author.trim().is_empty() {
            book.title.clone()
        } else {
            format!("{} — {}", book.author.trim(), book.title)
        };
        docx = docx.first_header(Header::new()).header(
            Header::new().add_paragraph(
                Paragraph::new()
                    .align(AlignmentType::Right)
                    .add_run(Run::new().add_text(header).size(20)),
            ),
        );
    }

    docx = title_page(t, book, docx);

    let paragraph = |indented: bool| {
        Paragraph::new()
            .align(t.alignment)
            .line_spacing(spacing(t, 0, 0))
            .widow_control(true)
            .indent(
                None,
                Some(SpecialIndentType::FirstLine(if indented {
                    t.indent
                } else {
                    0
                })),
                None,
                None,
            )
    };

    for chapter in &book.chapters {
        let before = if t.manuscript { 1440 } else { 2268 };
        docx = docx.add_paragraph(
            Paragraph::new()
                .page_break_before(true)
                .keep_next(true)
                .outline_lvl(0)
                .align(AlignmentType::Center)
                .line_spacing(spacing(t, before, 720))
                .add_run(
                    Run::new()
                        .add_text(chapter.title.as_str())
                        .size(t.size + 10),
                ),
        );
        // Pas d'alinéa après un titre ou un séparateur.
        let mut indented = false;
        for block in &chapter.blocks {
            match block {
                Block::Paragraph(s) => {
                    docx = docx.add_paragraph(runs(paragraph(indented), s, None));
                    indented = true;
                }
                Block::Separator => {
                    docx = docx
                        .add_paragraph(centered_text(t, "* * *", t.size, 240, 240).keep_next(true));
                    indented = false;
                }
                Block::Heading { level, segments } => {
                    let size = if *level <= 2 { t.size + 4 } else { t.size + 2 };
                    let p = Paragraph::new()
                        .keep_next(true)
                        .align(AlignmentType::Center)
                        .line_spacing(spacing(t, 360, 240));
                    let s: Vec<Segment> = segments
                        .iter()
                        .cloned()
                        .map(|mut s| {
                            s.bold = true;
                            s
                        })
                        .collect();
                    docx = docx.add_paragraph(runs(p, &s, Some(size)));
                    indented = false;
                }
                Block::Quote(paragraphs) => {
                    let last = paragraphs.len().saturating_sub(1);
                    for (i, s) in paragraphs.iter().enumerate() {
                        let p = Paragraph::new()
                            .align(t.alignment)
                            .line_spacing(spacing(
                                t,
                                if i == 0 { 200 } else { 0 },
                                if i == last { 200 } else { 0 },
                            ))
                            .indent(Some(t.indent), None, Some(t.indent), None);
                        docx = docx.add_paragraph(runs(p, s, None));
                    }
                    indented = false;
                }
            }
        }
    }

    let mut buffer = Cursor::new(Vec::new());
    docx.build()
        .pack(&mut buffer)
        .map_err(|e| Error::Invalid(format!("export DOCX impossible : {e}")))?;
    Ok(buffer.into_inner())
}

/// DOCX mis en page comme un roman imprimé.
pub(crate) fn novel(book: &Book) -> Result<Vec<u8>> {
    generate(book, &NOVEL)
}

/// DOCX aux normes des manuscrits soumis aux éditeurs.
pub(crate) fn manuscript(book: &Book) -> Result<Vec<u8>> {
    generate(book, &MANUSCRIPT)
}
