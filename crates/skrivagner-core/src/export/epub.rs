//! Export EPUB 3 : une page XHTML par chapitre.

use epub_builder::{EpubBuilder, EpubContent, EpubVersion, ReferenceType, ZipLibrary};

use super::modele::{Bloc, Livre, Segment};
use crate::erreur::{Erreur, Resultat};

const FEUILLE_DE_STYLE: &str = r#"body { margin: 0 5%; font-family: serif; line-height: 1.4; }
p { margin: 0; text-indent: 1.5em; text-align: justify; hyphens: auto; -epub-hyphens: auto; -webkit-hyphens: auto; }
p.premier { text-indent: 0; }
h1 { font-weight: normal; font-size: 1.6em; text-align: center; margin: 3em 0 2em; page-break-before: always; break-before: page; }
h2, h3, h4 { font-weight: bold; font-size: 1.1em; text-align: center; margin: 1.5em 0 1em; }
p.separateur { text-indent: 0; text-align: center; margin: 1em 0; }
blockquote { margin: 1em 2em; }
blockquote p { text-indent: 0; }
.titre-livre { margin-top: 30%; text-align: center; }
.titre-livre h1 { margin: 0 0 1em; page-break-before: auto; break-before: auto; font-size: 2em; }
.titre-livre p.auteur { text-indent: 0; text-align: center; font-size: 1.2em; }
"#;

/// Échappe le texte pour XHTML.
fn echapper(texte: &str) -> String {
    let mut sortie = String::with_capacity(texte.len());
    for c in texte.chars() {
        match c {
            '&' => sortie.push_str("&amp;"),
            '<' => sortie.push_str("&lt;"),
            '>' => sortie.push_str("&gt;"),
            '"' => sortie.push_str("&quot;"),
            // Caractères interdits en XML 1.0.
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => sortie.push(c),
        }
    }
    sortie
}

fn segments(segs: &[Segment]) -> String {
    let mut html = String::new();
    for s in segs {
        if s.est_saut_de_ligne() {
            html.push_str("<br/>");
            continue;
        }
        let texte = echapper(&s.texte);
        match (s.italique, s.gras) {
            (true, true) => html.push_str(&format!("<strong><em>{texte}</em></strong>")),
            (false, true) => html.push_str(&format!("<strong>{texte}</strong>")),
            (true, false) => html.push_str(&format!("<em>{texte}</em>")),
            (false, false) => html.push_str(&texte),
        }
    }
    html
}

fn page(titre: &str, corps: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"fr\" lang=\"fr\">\n\
<head>\n<meta charset=\"UTF-8\"/>\n<title>{}</title>\n\
<link rel=\"stylesheet\" type=\"text/css\" href=\"stylesheet.css\"/>\n</head>\n\
<body>\n{corps}</body>\n</html>\n",
        echapper(titre)
    )
}

fn chapitre_xhtml(titre: &str, blocs: &[Bloc]) -> String {
    let mut corps = format!(
        "<section epub:type=\"chapter\">\n<h1>{}</h1>\n",
        echapper(titre)
    );
    let mut premier = true;
    for bloc in blocs {
        match bloc {
            Bloc::Paragraphe(s) => {
                let classe = if premier { " class=\"premier\"" } else { "" };
                corps.push_str(&format!("<p{classe}>{}</p>\n", segments(s)));
                premier = false;
            }
            Bloc::Separateur => {
                corps.push_str("<p class=\"separateur\">* * *</p>\n");
                premier = true;
            }
            Bloc::Titre {
                niveau,
                segments: s,
            } => {
                let n = (*niveau).clamp(2, 4);
                corps.push_str(&format!("<h{n}>{}</h{n}>\n", segments(s)));
                premier = true;
            }
            Bloc::Citation(paragraphes) => {
                corps.push_str("<blockquote>\n");
                for s in paragraphes {
                    corps.push_str(&format!("<p>{}</p>\n", segments(s)));
                }
                corps.push_str("</blockquote>\n");
                premier = true;
            }
        }
    }
    corps.push_str("</section>\n");
    page(titre, &corps)
}

fn erreur(e: epub_builder::Error) -> Erreur {
    Erreur::Invalide(format!("export EPUB impossible : {e}"))
}

pub(crate) fn generer(livre: &Livre) -> Resultat<Vec<u8>> {
    let mut epub = EpubBuilder::new(ZipLibrary::new().map_err(erreur)?).map_err(erreur)?;
    epub.epub_version(EpubVersion::V30);
    epub.set_title(livre.titre.as_str());
    if !livre.auteur.trim().is_empty() {
        epub.add_author(livre.auteur.trim());
    }
    epub.set_languages(vec!["fr".into()]);
    epub.set_generator("Skrivagner");
    epub.set_toc_name("Table des matières");
    epub.stylesheet(FEUILLE_DE_STYLE.as_bytes())
        .map_err(erreur)?;

    let mut titre = format!(
        "<section class=\"titre-livre\" epub:type=\"titlepage\">\n<h1>{}</h1>\n",
        echapper(&livre.titre)
    );
    if !livre.auteur.trim().is_empty() {
        titre.push_str(&format!(
            "<p class=\"auteur\">{}</p>\n",
            echapper(livre.auteur.trim())
        ));
    }
    titre.push_str("</section>\n");
    let titre = page(&livre.titre, &titre);
    epub.add_content(
        EpubContent::new("titre.xhtml", titre.as_bytes())
            .title(livre.titre.as_str())
            .reftype(ReferenceType::TitlePage),
    )
    .map_err(erreur)?;
    epub.inline_toc();

    for (i, chapitre) in livre.chapitres.iter().enumerate() {
        let xhtml = chapitre_xhtml(&chapitre.titre, &chapitre.blocs);
        let mut contenu =
            EpubContent::new(format!("chapitre-{:03}.xhtml", i + 1), xhtml.as_bytes())
                .title(chapitre.titre.as_str());
        if i == 0 {
            contenu = contenu.reftype(ReferenceType::Text);
        }
        epub.add_content(contenu).map_err(erreur)?;
    }

    let mut sortie = Vec::new();
    epub.generate(&mut sortie).map_err(erreur)?;
    Ok(sortie)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echappement_xhtml() {
        assert_eq!(
            echapper("<a & \"b\">\u{00A0}l'été"),
            "&lt;a &amp; &quot;b&quot;&gt;\u{00A0}l'été"
        );
    }
}
