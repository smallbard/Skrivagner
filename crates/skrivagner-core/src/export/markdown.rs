//! Export en un seul fichier Markdown.

use super::modele::{Bloc, Livre, Segment};

/// Échappe les caractères qui seraient interprétés comme du balisage.
fn echapper(texte: &str, debut_de_ligne: bool) -> String {
    let mut sortie = String::with_capacity(texte.len());
    for c in texte.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '<') {
            sortie.push('\\');
        }
        sortie.push(c);
    }
    if debut_de_ligne {
        // Chiffres suivis de `.` ou `)` : début de liste numérotée.
        let chiffres = sortie.len()
            - sortie
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .len();
        if sortie.starts_with(['#', '>', '-', '+', '=', '|']) {
            sortie.insert(0, '\\');
        } else if chiffres > 0 && sortie[chiffres..].starts_with(['.', ')']) {
            sortie.insert(chiffres, '\\');
        }
    }
    sortie
}

/// Écrit des segments stylés ; les espaces en bord de segment sont sorties
/// des marques d'emphase pour rester valides.
fn segments(segs: &[Segment]) -> String {
    let mut sortie = String::new();
    let mut debut_de_ligne = true;
    for s in segs {
        if s.est_saut_de_ligne() {
            sortie.push_str("\\\n");
            debut_de_ligne = true;
            continue;
        }
        let marque = match (s.italique, s.gras) {
            (true, true) => "***",
            (false, true) => "**",
            (true, false) => "*",
            (false, false) => "",
        };
        let coeur = s.texte.trim_matches(' ');
        if marque.is_empty() || coeur.is_empty() {
            sortie.push_str(&echapper(&s.texte, debut_de_ligne));
        } else {
            let avant = &s.texte[..s.texte.len() - s.texte.trim_start_matches(' ').len()];
            let apres = &s.texte[s.texte.trim_end_matches(' ').len()..];
            sortie.push_str(avant);
            sortie.push_str(marque);
            sortie.push_str(&echapper(coeur, false));
            sortie.push_str(marque);
            sortie.push_str(apres);
        }
        debut_de_ligne = false;
    }
    sortie
}

pub(crate) fn generer(livre: &Livre) -> String {
    let mut md = format!("# {}\n\n", echapper(&livre.titre, false));
    if !livre.auteur.trim().is_empty() {
        md.push_str(&format!("*{}*\n\n", echapper(livre.auteur.trim(), false)));
    }
    for chapitre in &livre.chapitres {
        md.push_str(&format!("## {}\n\n", echapper(&chapitre.titre, false)));
        for bloc in &chapitre.blocs {
            match bloc {
                Bloc::Paragraphe(s) => {
                    md.push_str(&segments(s));
                    md.push_str("\n\n");
                }
                Bloc::Separateur => md.push_str("* * *\n\n"),
                Bloc::Titre {
                    niveau,
                    segments: s,
                } => {
                    let dieses = "#".repeat((*niveau as usize + 1).min(6));
                    md.push_str(&format!("{dieses} {}\n\n", segments(s)));
                }
                Bloc::Citation(paragraphes) => {
                    for (i, p) in paragraphes.iter().enumerate() {
                        if i > 0 {
                            md.push_str(">\n");
                        }
                        for ligne in segments(p).lines() {
                            md.push_str("> ");
                            md.push_str(ligne);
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
    fn echappement() {
        assert_eq!(echapper("a*b_c", false), "a\\*b\\_c");
        assert_eq!(echapper("# x", true), "\\# x");
        assert_eq!(echapper("1984. Année", true), "1984\\. Année");
        assert_eq!(echapper("1984 fut", true), "1984 fut");
        assert_eq!(echapper("- Oui", true), "\\- Oui");
    }
}
