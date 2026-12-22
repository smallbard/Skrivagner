//! Exports du roman : DOCX (roman ou manuscrit), EPUB, PDF et Markdown.
//!
//! Le récit (chapitres dans l'ordre du manifeste, scènes séparées par
//! « * * * ») est d'abord converti en une représentation intermédiaire
//! commune (voir [`model`]) que chaque format met ensuite en forme. Les
//! titres de scènes, simples titres de travail, ne sont pas exportés.

mod docx;
mod epub;
mod markdown;
mod model;
mod pdf;

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Result, WithPath};
use crate::project::Project;
use model::Book;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    /// Document Word mis en page comme un roman.
    Docx,
    /// Document Word aux normes des manuscrits envoyés aux éditeurs.
    Manuscript,
    Epub,
    Pdf,
    Markdown,
}

impl ExportFormat {
    /// Extension de fichier usuelle, sans le point.
    pub fn extension(&self) -> &'static str {
        match self {
            ExportFormat::Docx | ExportFormat::Manuscript => "docx",
            ExportFormat::Epub => "epub",
            ExportFormat::Pdf => "pdf",
            ExportFormat::Markdown => "md",
        }
    }
}

/// Exporte le roman au format demandé dans le fichier `destination`.
pub fn export(project: &Project, format: ExportFormat, destination: &Path) -> Result<()> {
    let book = Book::from_project(project)?;
    let bytes = match format {
        ExportFormat::Docx => docx::novel(&book)?,
        ExportFormat::Manuscript => docx::manuscript(&book)?,
        ExportFormat::Epub => epub::generate(&book)?,
        ExportFormat::Pdf => pdf::generate(&book)?,
        ExportFormat::Markdown => markdown::generate(&book).into_bytes(),
    };
    std::fs::write(destination, bytes).with_path(destination)
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    const NBSP: char = '\u{00A0}';
    const NARROW: char = '\u{202F}';

    fn project() -> (tempfile::TempDir, Project) {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::create(dir.path(), "Le Phare & la <Mer>", "Anne Autrice").unwrap();
        let c1 = p.add_chapter("L’arrivée").unwrap();
        let c2 = p.add_chapter("La tempête").unwrap();
        let texts = [
            (
                &c1,
                "Titre de travail A",
                format!(
                    "Le vent soufflait{NARROW}; Jeanne regardait la *mer*.\n\nElle dit{NBSP}: «{NBSP}**Jamais**{NBSP}!{NBSP}»\n\n***\n\nLe lendemain, rien."
                ),
            ),
            (
                &c1,
                "Titre de travail B",
                "Une deuxième scène.\n\n> Une lettre ancienne.".to_owned(),
            ),
            (
                &c2,
                "Titre de travail C",
                "## Plus tard\n\nLa nuit tomba sur le *phare*.".to_owned(),
            ),
            (&c2, "Titre de travail D", String::new()),
        ];
        for (chapter, title, text) in texts {
            let id = p.add_scene(chapter, title).unwrap();
            let mut scene = p.read_scene(&id).unwrap();
            scene.text = text;
            p.write_scene(&scene).unwrap();
        }
        (dir, p)
    }

    fn open_zip(path: &Path) -> zip::ZipArchive<std::fs::File> {
        zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap()
    }

    fn entry(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> String {
        let mut text = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    #[test]
    fn intermediate_representation() {
        let (_dir, p) = project();
        let book = Book::from_project(&p).unwrap();
        assert_eq!(book.chapters.len(), 2);
        let c1 = &book.chapters[0];
        // 2 paragraphes, séparateur interne, paragraphe, séparateur de scène,
        // paragraphe, citation.
        let separators = c1
            .blocks
            .iter()
            .filter(|b| **b == model::Block::Separator)
            .count();
        assert_eq!(separators, 2);
        assert_eq!(c1.blocks.len(), 7);
        // La scène vide n'ajoute pas de séparateur final.
        assert_ne!(
            book.chapters[1].blocks.last(),
            Some(&model::Block::Separator)
        );
        assert!(book.stats.words > 20);
    }

    #[test]
    fn export_markdown() {
        let (dir, p) = project();
        let dest = dir.path().join("roman.md");
        export(&p, ExportFormat::Markdown, &dest).unwrap();
        let md = std::fs::read_to_string(&dest).unwrap();
        assert!(md.starts_with("# Le Phare & la \\<Mer>\n"));
        assert!(md.contains("## L’arrivée\n"));
        assert!(md.contains("## La tempête\n"));
        assert!(md.contains(&format!("soufflait{NARROW}; Jeanne regardait la *mer*.")));
        assert!(md.contains(&format!("«{NBSP}**Jamais**{NBSP}!{NBSP}»")));
        assert!(md.contains("\n* * *\n"));
        assert!(md.contains("> Une lettre ancienne."));
        assert!(md.contains("### Plus tard"));
        assert!(!md.contains("Titre de travail"));
        // Le Markdown produit se relit en un contenu identique.
        let reread = model::parse(
            md.split_once("## L’arrivée\n")
                .unwrap()
                .1
                .split("## La tempête")
                .next()
                .unwrap(),
        );
        assert_eq!(reread, Book::from_project(&p).unwrap().chapters[0].blocks);
    }

    #[test]
    fn export_docx_and_manuscript() {
        let (dir, p) = project();
        for format in [ExportFormat::Docx, ExportFormat::Manuscript] {
            let dest = dir.path().join(format!("roman-{format:?}.docx"));
            export(&p, format, &dest).unwrap();
            let xml = entry(&mut open_zip(&dest), "word/document.xml");
            assert!(xml.contains("Le Phare &amp; la &lt;Mer&gt;"), "{format:?}");
            assert!(xml.contains("Anne Autrice"));
            assert!(xml.contains("L’arrivée"));
            assert!(xml.contains(&format!("soufflait{NARROW}; Jeanne regardait la ")));
            assert!(xml.contains("<w:i />") || xml.contains("<w:i/>"));
            assert!(xml.contains(&format!("{NBSP}!{NBSP}»")));
            assert!(xml.contains("* * *"));
            assert!(xml.contains("w:pageBreakBefore"));
            assert!(!xml.contains("Titre de travail"));
            if format == ExportFormat::Manuscript {
                assert!(xml.contains(" mots — "));
                assert!(xml.contains("w:line=\"480\""));
            }
        }
    }

    #[test]
    fn export_epub() {
        let (dir, p) = project();
        let dest = dir.path().join("roman.epub");
        export(&p, ExportFormat::Epub, &dest).unwrap();
        let mut archive = open_zip(&dest);
        assert_eq!(archive.by_index(0).unwrap().name().unwrap(), "mimetype");
        let names: Vec<String> = archive
            .file_names()
            .map(|n| n.unwrap().into_owned())
            .collect();
        let chapters: Vec<&String> = names.iter().filter(|n| n.contains("chapter-")).collect();
        assert_eq!(chapters.len(), 2, "{names:?}");
        let c1 = entry(
            &mut archive,
            chapters
                .iter()
                .find(|n| n.ends_with("chapter-001.xhtml"))
                .unwrap(),
        );
        assert!(c1.contains("<h1>L’arrivée</h1>"));
        assert!(c1.contains("<em>mer</em>"));
        assert!(c1.contains(&format!("«{NBSP}<strong>Jamais</strong>")));
        assert!(c1.contains("<p class=\"separator\">* * *</p>"));
        assert!(c1.contains("<blockquote>"));
        let opf_name = names.iter().find(|n| n.ends_with(".opf")).unwrap().clone();
        let opf = entry(&mut archive, &opf_name);
        assert!(opf.contains("Le Phare &amp; la &lt;Mer&gt;"));
        assert!(opf.contains(">fr<"));
    }

    #[test]
    fn export_pdf() {
        let (dir, p) = project();
        let dest = dir.path().join("roman.pdf");
        export(&p, ExportFormat::Pdf, &dest).unwrap();
        let bytes = std::fs::read(&dest).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(
            bytes.len() > 2_000 && bytes.len() < 5_000_000,
            "{}",
            bytes.len()
        );
    }

    #[test]
    fn typst_source_escaped() {
        let (_dir, p) = project();
        let source = pdf::source(&Book::from_project(&p).unwrap());
        assert!(source.contains("#emph(\"mer\")"));
        assert!(source.contains(&format!(
            "#(\"Elle dit{NBSP}: «{NBSP}\")#strong(\"Jamais\")"
        )));
    }
}
