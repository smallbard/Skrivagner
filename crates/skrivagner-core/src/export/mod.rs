//! Exports du roman : DOCX (roman ou manuscrit), EPUB, PDF et Markdown.
//!
//! Le récit (chapitres dans l'ordre du manifeste, scènes séparées par
//! « * * * ») est d'abord converti en une représentation intermédiaire
//! commune (voir [`modele`]) que chaque format met ensuite en forme. Les
//! titres de scènes, simples titres de travail, ne sont pas exportés.

mod docx;
mod epub;
mod markdown;
mod modele;
mod pdf;

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::erreur::{AvecChemin, Resultat};
use crate::projet::Projet;
use modele::Livre;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// Document Word mis en page comme un roman.
    Docx,
    /// Document Word aux normes des manuscrits envoyés aux éditeurs.
    Manuscrit,
    Epub,
    Pdf,
    Markdown,
}

impl Format {
    /// Extension de fichier usuelle, sans le point.
    pub fn extension(&self) -> &'static str {
        match self {
            Format::Docx | Format::Manuscrit => "docx",
            Format::Epub => "epub",
            Format::Pdf => "pdf",
            Format::Markdown => "md",
        }
    }
}

/// Exporte le roman au format demandé dans le fichier `destination`.
pub fn exporter(projet: &Projet, format: Format, destination: &Path) -> Resultat<()> {
    let livre = Livre::depuis_projet(projet)?;
    let octets = match format {
        Format::Docx => docx::roman(&livre)?,
        Format::Manuscrit => docx::manuscrit(&livre)?,
        Format::Epub => epub::generer(&livre)?,
        Format::Pdf => pdf::generer(&livre)?,
        Format::Markdown => markdown::generer(&livre).into_bytes(),
    };
    std::fs::write(destination, octets).chemin(destination)
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    const NBSP: char = '\u{00A0}';
    const FINE: char = '\u{202F}';

    fn projet() -> (tempfile::TempDir, Projet) {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Projet::creer(dir.path(), "Le Phare & la <Mer>", "Anne Autrice").unwrap();
        let c1 = p.ajouter_chapitre("L’arrivée").unwrap();
        let c2 = p.ajouter_chapitre("La tempête").unwrap();
        let textes = [
            (
                &c1,
                "Titre de travail A",
                format!(
                    "Le vent soufflait{FINE}; Jeanne regardait la *mer*.\n\nElle dit{NBSP}: «{NBSP}**Jamais**{NBSP}!{NBSP}»\n\n***\n\nLe lendemain, rien."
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
        for (chapitre, titre, texte) in textes {
            let id = p.ajouter_scene(chapitre, titre).unwrap();
            let mut scene = p.lire_scene(&id).unwrap();
            scene.texte = texte;
            p.ecrire_scene(&scene).unwrap();
        }
        (dir, p)
    }

    fn lire_zip(chemin: &Path) -> zip::ZipArchive<std::fs::File> {
        zip::ZipArchive::new(std::fs::File::open(chemin).unwrap()).unwrap()
    }

    fn entree(archive: &mut zip::ZipArchive<std::fs::File>, nom: &str) -> String {
        let mut texte = String::new();
        archive
            .by_name(nom)
            .unwrap()
            .read_to_string(&mut texte)
            .unwrap();
        texte
    }

    #[test]
    fn representation_intermediaire() {
        let (_dir, p) = projet();
        let livre = Livre::depuis_projet(&p).unwrap();
        assert_eq!(livre.chapitres.len(), 2);
        let c1 = &livre.chapitres[0];
        // 2 paragraphes, séparateur interne, paragraphe, séparateur de scène,
        // paragraphe, citation.
        let separateurs = c1
            .blocs
            .iter()
            .filter(|b| **b == modele::Bloc::Separateur)
            .count();
        assert_eq!(separateurs, 2);
        assert_eq!(c1.blocs.len(), 7);
        // La scène vide n'ajoute pas de séparateur final.
        assert_ne!(
            livre.chapitres[1].blocs.last(),
            Some(&modele::Bloc::Separateur)
        );
        assert!(livre.statistiques.mots > 20);
    }

    #[test]
    fn export_markdown() {
        let (dir, p) = projet();
        let dest = dir.path().join("roman.md");
        exporter(&p, Format::Markdown, &dest).unwrap();
        let md = std::fs::read_to_string(&dest).unwrap();
        assert!(md.starts_with("# Le Phare & la \\<Mer>\n"));
        assert!(md.contains("## L’arrivée\n"));
        assert!(md.contains("## La tempête\n"));
        assert!(md.contains(&format!("soufflait{FINE}; Jeanne regardait la *mer*.")));
        assert!(md.contains(&format!("«{NBSP}**Jamais**{NBSP}!{NBSP}»")));
        assert!(md.contains("\n* * *\n"));
        assert!(md.contains("> Une lettre ancienne."));
        assert!(md.contains("### Plus tard"));
        assert!(!md.contains("Titre de travail"));
        // Le Markdown produit se relit en un contenu identique.
        let relu = modele::analyser(
            md.split_once("## L’arrivée\n")
                .unwrap()
                .1
                .split("## La tempête")
                .next()
                .unwrap(),
        );
        assert_eq!(relu, Livre::depuis_projet(&p).unwrap().chapitres[0].blocs);
    }

    #[test]
    fn export_docx_et_manuscrit() {
        let (dir, p) = projet();
        for format in [Format::Docx, Format::Manuscrit] {
            let dest = dir.path().join(format!("roman-{format:?}.docx"));
            exporter(&p, format, &dest).unwrap();
            let xml = entree(&mut lire_zip(&dest), "word/document.xml");
            assert!(xml.contains("Le Phare &amp; la &lt;Mer&gt;"), "{format:?}");
            assert!(xml.contains("Anne Autrice"));
            assert!(xml.contains("L’arrivée"));
            assert!(xml.contains(&format!("soufflait{FINE}; Jeanne regardait la ")));
            assert!(xml.contains("<w:i />") || xml.contains("<w:i/>"));
            assert!(xml.contains(&format!("{NBSP}!{NBSP}»")));
            assert!(xml.contains("* * *"));
            assert!(xml.contains("w:pageBreakBefore"));
            assert!(!xml.contains("Titre de travail"));
            if format == Format::Manuscrit {
                assert!(xml.contains(" mots — "));
                assert!(xml.contains("w:line=\"480\""));
            }
        }
    }

    #[test]
    fn export_epub() {
        let (dir, p) = projet();
        let dest = dir.path().join("roman.epub");
        exporter(&p, Format::Epub, &dest).unwrap();
        let mut archive = lire_zip(&dest);
        assert_eq!(archive.by_index(0).unwrap().name().unwrap(), "mimetype");
        let noms: Vec<String> = archive
            .file_names()
            .map(|n| n.unwrap().into_owned())
            .collect();
        let chapitres: Vec<&String> = noms.iter().filter(|n| n.contains("chapitre-")).collect();
        assert_eq!(chapitres.len(), 2, "{noms:?}");
        let c1 = entree(
            &mut archive,
            chapitres
                .iter()
                .find(|n| n.ends_with("chapitre-001.xhtml"))
                .unwrap(),
        );
        assert!(c1.contains("<h1>L’arrivée</h1>"));
        assert!(c1.contains("<em>mer</em>"));
        assert!(c1.contains(&format!("«{NBSP}<strong>Jamais</strong>")));
        assert!(c1.contains("<p class=\"separateur\">* * *</p>"));
        assert!(c1.contains("<blockquote>"));
        let opf_nom = noms.iter().find(|n| n.ends_with(".opf")).unwrap().clone();
        let opf = entree(&mut archive, &opf_nom);
        assert!(opf.contains("Le Phare &amp; la &lt;Mer&gt;"));
        assert!(opf.contains(">fr<"));
    }

    #[test]
    fn export_pdf() {
        let (dir, p) = projet();
        let dest = dir.path().join("roman.pdf");
        exporter(&p, Format::Pdf, &dest).unwrap();
        let octets = std::fs::read(&dest).unwrap();
        assert!(octets.starts_with(b"%PDF"));
        assert!(
            octets.len() > 2_000 && octets.len() < 5_000_000,
            "{}",
            octets.len()
        );
    }

    #[test]
    fn source_typst_echappee() {
        let (_dir, p) = projet();
        let source = pdf::source(&Livre::depuis_projet(&p).unwrap());
        assert!(source.contains("#emph(\"mer\")"));
        assert!(source.contains(&format!(
            "#(\"Elle dit{NBSP}: «{NBSP}\")#strong(\"Jamais\")"
        )));
    }
}
