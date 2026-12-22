//! Export DOCX : mise en page « roman » ou manuscrit aux normes éditoriales.
//!
//! Unités Word : les longueurs sont en vingtièmes de point (twips,
//! 567 ≈ 1 cm) et les tailles de police en demi-points.

use std::io::Cursor;

use docx_rs::{
    AlignmentType, BreakType, Docx, Footer, Header, LineSpacing, LineSpacingType, PageMargin,
    PageNum, Paragraph, Run, RunFonts, SpecialIndentType,
};

use super::modele::{Bloc, Livre, Segment, nombre_fr};
use crate::erreur::{Erreur, Resultat};

/// Paramètres de mise en page propres à chaque variante.
struct Gabarit {
    police: &'static str,
    /// Taille du texte courant, en demi-points.
    taille: usize,
    /// Interligne (240 = simple, 480 = double).
    interligne: i32,
    /// Largeur et hauteur de page, en twips.
    page: (u32, u32),
    /// Marges (haut, extérieur, bas, intérieur), en twips.
    marges: (i32, i32, i32, i32),
    alinea: i32,
    alignement: AlignmentType,
    manuscrit: bool,
}

const ROMAN: Gabarit = Gabarit {
    police: "Georgia",
    taille: 22,
    interligne: 276,
    // 14,8 × 21 cm (A5).
    page: (8391, 11906),
    marges: (1134, 964, 1247, 1134),
    alinea: 340,
    alignement: AlignmentType::Both,
    manuscrit: false,
};

const MANUSCRIT: Gabarit = Gabarit {
    police: "Times New Roman",
    taille: 24,
    interligne: 480,
    // A4, marges de 2,5 cm.
    page: (11906, 16838),
    marges: (1418, 1418, 1418, 1418),
    alinea: 567,
    alignement: AlignmentType::Left,
    manuscrit: true,
};

fn espacement(g: &Gabarit, avant: u32, apres: u32) -> LineSpacing {
    LineSpacing::new()
        .line_rule(LineSpacingType::Auto)
        .line(g.interligne)
        .before(avant)
        .after(apres)
}

fn runs(mut p: Paragraph, segments: &[Segment], taille: Option<usize>) -> Paragraph {
    for s in segments {
        if s.est_saut_de_ligne() {
            p = p.add_run(Run::new().add_break(BreakType::TextWrapping));
            continue;
        }
        let mut r = Run::new().add_text(s.texte.as_str());
        if s.italique {
            r = r.italic();
        }
        if s.gras {
            r = r.bold();
        }
        if let Some(t) = taille {
            r = r.size(t);
        }
        p = p.add_run(r);
    }
    p
}

fn texte_centre(g: &Gabarit, texte: &str, taille: usize, avant: u32, apres: u32) -> Paragraph {
    Paragraph::new()
        .align(AlignmentType::Center)
        .line_spacing(espacement(g, avant, apres))
        .add_run(Run::new().add_text(texte).size(taille))
}

fn page_de_titre(g: &Gabarit, livre: &Livre, mut docx: Docx) -> Docx {
    let haut = if g.manuscrit { 3600 } else { 2800 };
    docx =
        docx.add_paragraph(texte_centre(g, &livre.titre, g.taille * 2, haut, 480).keep_next(true));
    if !livre.auteur.trim().is_empty() {
        docx = docx.add_paragraph(texte_centre(g, livre.auteur.trim(), g.taille + 4, 240, 0));
    }
    if g.manuscrit {
        let s = &livre.statistiques;
        let comptes = format!(
            "{} mots — {} signes espaces comprises ({} feuillets)",
            nombre_fr(s.mots),
            nombre_fr(s.signes),
            format!("{:.1}", s.feuillets).replace('.', ",")
        );
        docx = docx.add_paragraph(texte_centre(g, &comptes, g.taille, 1440, 0));
    }
    docx
}

fn generer(livre: &Livre, g: &Gabarit) -> Resultat<Vec<u8>> {
    let (haut, ext, bas, int) = g.marges;
    let mut docx = Docx::new()
        .page_size(g.page.0, g.page.1)
        .page_margin(
            PageMargin::new()
                .top(haut)
                .bottom(bas)
                .left(int)
                .right(ext)
                .header(708)
                .footer(567),
        )
        .default_fonts(
            RunFonts::new()
                .ascii(g.police)
                .hi_ansi(g.police)
                .cs(g.police)
                .east_asia(g.police),
        )
        .default_size(g.taille)
        .default_line_spacing(espacement(g, 0, 0))
        .title_pg()
        .first_footer(Footer::new())
        .footer(
            Footer::new().add_paragraph(
                Paragraph::new()
                    .align(AlignmentType::Center)
                    .add_page_num(PageNum::new()),
            ),
        );
    if g.manuscrit {
        let entete = if livre.auteur.trim().is_empty() {
            livre.titre.clone()
        } else {
            format!("{} — {}", livre.auteur.trim(), livre.titre)
        };
        docx = docx.first_header(Header::new()).header(
            Header::new().add_paragraph(
                Paragraph::new()
                    .align(AlignmentType::Right)
                    .add_run(Run::new().add_text(entete).size(20)),
            ),
        );
    }

    docx = page_de_titre(g, livre, docx);

    let paragraphe = |alinea: bool| {
        Paragraph::new()
            .align(g.alignement)
            .line_spacing(espacement(g, 0, 0))
            .widow_control(true)
            .indent(
                None,
                Some(SpecialIndentType::FirstLine(if alinea {
                    g.alinea
                } else {
                    0
                })),
                None,
                None,
            )
    };

    for chapitre in &livre.chapitres {
        let avant = if g.manuscrit { 1440 } else { 2268 };
        docx = docx.add_paragraph(
            Paragraph::new()
                .page_break_before(true)
                .keep_next(true)
                .outline_lvl(0)
                .align(AlignmentType::Center)
                .line_spacing(espacement(g, avant, 720))
                .add_run(
                    Run::new()
                        .add_text(chapitre.titre.as_str())
                        .size(g.taille + 10),
                ),
        );
        // Pas d'alinéa après un titre ou un séparateur.
        let mut alinea = false;
        for bloc in &chapitre.blocs {
            match bloc {
                Bloc::Paragraphe(s) => {
                    docx = docx.add_paragraph(runs(paragraphe(alinea), s, None));
                    alinea = true;
                }
                Bloc::Separateur => {
                    docx = docx.add_paragraph(
                        texte_centre(g, "* * *", g.taille, 240, 240).keep_next(true),
                    );
                    alinea = false;
                }
                Bloc::Titre { niveau, segments } => {
                    let taille = if *niveau <= 2 {
                        g.taille + 4
                    } else {
                        g.taille + 2
                    };
                    let p = Paragraph::new()
                        .keep_next(true)
                        .align(AlignmentType::Center)
                        .line_spacing(espacement(g, 360, 240));
                    let s: Vec<Segment> = segments
                        .iter()
                        .cloned()
                        .map(|mut s| {
                            s.gras = true;
                            s
                        })
                        .collect();
                    docx = docx.add_paragraph(runs(p, &s, Some(taille)));
                    alinea = false;
                }
                Bloc::Citation(paragraphes) => {
                    let dernier = paragraphes.len().saturating_sub(1);
                    for (i, s) in paragraphes.iter().enumerate() {
                        let p = Paragraph::new()
                            .align(g.alignement)
                            .line_spacing(espacement(
                                g,
                                if i == 0 { 200 } else { 0 },
                                if i == dernier { 200 } else { 0 },
                            ))
                            .indent(Some(g.alinea), None, Some(g.alinea), None);
                        docx = docx.add_paragraph(runs(p, s, None));
                    }
                    alinea = false;
                }
            }
        }
    }

    let mut tampon = Cursor::new(Vec::new());
    docx.build()
        .pack(&mut tampon)
        .map_err(|e| Erreur::Invalide(format!("export DOCX impossible : {e}")))?;
    Ok(tampon.into_inner())
}

/// DOCX mis en page comme un roman imprimé.
pub(crate) fn roman(livre: &Livre) -> Resultat<Vec<u8>> {
    generer(livre, &ROMAN)
}

/// DOCX aux normes des manuscrits soumis aux éditeurs.
pub(crate) fn manuscrit(livre: &Livre) -> Resultat<Vec<u8>> {
    generer(livre, &MANUSCRIT)
}
