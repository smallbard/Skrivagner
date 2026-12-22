//! Typographie française (règles de l'Imprimerie nationale, simplifiées).
//!
//! - espace fine insécable (U+202F) avant `; ! ?` ;
//! - espace insécable (U+00A0) avant `:` et à l'intérieur des guillemets « » ;
//! - guillemets droits `"` → « » ;
//! - apostrophe droite `'` → `’` ;
//! - `...` → `…` ;
//! - tiret de dialogue en début de paragraphe (`-`, `--`, `–`) → tiret cadratin `—` suivi d'une espace insécable.
//!
//! La correction est idempotente : l'appliquer deux fois ne change rien.
//! L'éditeur applique les mêmes règles pendant la frappe (voir `src/lib/typography.ts`).

pub const NARROW_NBSP: char = '\u{202F}';
pub const NBSP: char = '\u{00A0}';

fn is_space(c: char) -> bool {
    c == ' ' || c == NARROW_NBSP || c == NBSP || c == '\t'
}

/// Corrige la typographie d'un texte (Markdown ou brut), paragraphe par paragraphe.
pub fn fix(text: &str) -> String {
    text.split('\n')
        .map(fix_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn fix_line(line: &str) -> String {
    let line = dialogue_dash(line);
    let line = line.replace("...", "…");
    let input: Vec<char> = line.chars().collect();
    let mut output: Vec<char> = Vec::with_capacity(input.len() + 8);
    // Guillemets : on alterne ouverture et fermeture sur la ligne,
    // en tenant compte des « » déjà présents.
    let mut quote_open = false;

    let mut i = 0;
    while i < input.len() {
        let c = input[i];
        let next = input.get(i + 1).copied();
        match c {
            '\'' => output.push('’'),
            '"' | '«' | '»' => {
                let opening = match c {
                    '«' => true,
                    '»' => false,
                    _ => !quote_open,
                };
                if opening {
                    output.push('«');
                    output.push(NBSP);
                    // Saute les espaces qui suivaient le guillemet.
                    while input.get(i + 1).is_some_and(|&c| is_space(c)) {
                        i += 1;
                    }
                } else {
                    remove_trailing_spaces(&mut output);
                    output.push(NBSP);
                    output.push('»');
                }
                quote_open = opening;
            }
            ';' | '!' | '?' => {
                let previous = output.last().copied();
                // Pas d'espace entre deux ponctuations (« ?! ») ni en début de ligne.
                let after_punctuation = matches!(previous, Some(';' | '!' | '?' | '…'));
                if after_punctuation {
                    output.push(c);
                } else if previous.is_some() {
                    remove_trailing_spaces(&mut output);
                    if !output.is_empty() {
                        output.push(NARROW_NBSP);
                    }
                    output.push(c);
                } else {
                    output.push(c);
                }
            }
            ':' => {
                let previous = output.last().copied();
                let attached_before = previous.is_some_and(|p| !is_space(p));
                let attached_after = next.is_some_and(|s| !is_space(s));
                // « 10:30 », « http:// » : on ne touche à rien.
                if attached_before && attached_after {
                    output.push(c);
                } else if previous.is_some() {
                    remove_trailing_spaces(&mut output);
                    if !output.is_empty() {
                        output.push(NBSP);
                    }
                    output.push(c);
                } else {
                    output.push(c);
                }
            }
            _ => output.push(c),
        }
        i += 1;
    }
    output.into_iter().collect()
}

fn remove_trailing_spaces(v: &mut Vec<char>) {
    while v.last().is_some_and(|&c| is_space(c)) {
        v.pop();
    }
}

fn dialogue_dash(line: &str) -> String {
    let start = line.len() - line.trim_start().len();
    let (indentation, rest) = line.split_at(start);
    for prefix in ["--", "–", "—", "-"] {
        if let Some(after) = rest.strip_prefix(prefix)
            && after.starts_with(is_space)
        {
            let after = after.trim_start_matches(is_space);
            return format!("{indentation}—{NBSP}{after}");
        }
    }
    line.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: char = NARROW_NBSP;
    const N: char = NBSP;

    #[test]
    fn high_punctuation() {
        assert_eq!(fix("Vraiment? Oui!"), format!("Vraiment{F}? Oui{F}!"));
        assert_eq!(fix("Vraiment ? Oui !"), format!("Vraiment{F}? Oui{F}!"));
        assert_eq!(fix("Quoi?!"), format!("Quoi{F}?!"));
        assert_eq!(fix("Il dit: non"), format!("Il dit{N}: non"));
        assert_eq!(fix("à 10:30 sur http://x.fr"), "à 10:30 sur http://x.fr");
    }

    #[test]
    fn quotes_and_apostrophes() {
        assert_eq!(
            fix("Il dit \"c'est fini\" puis partit."),
            format!("Il dit «{N}c’est fini{N}» puis partit.")
        );
        assert_eq!(fix("« Bonjour »"), format!("«{N}Bonjour{N}»"));
    }

    #[test]
    fn dialogue_and_ellipsis() {
        assert_eq!(fix("- Viens... vite."), format!("—{N}Viens… vite."));
        assert_eq!(fix("-- Non."), format!("—{N}Non."));
        assert_eq!(
            fix("Un mot-composé - et une incise"),
            "Un mot-composé - et une incise"
        );
    }

    #[test]
    fn idempotence() {
        let t = "- Tu viens ? demanda-t-il. \"Oui\" : c'est sûr... Quoi?!";
        let once = fix(t);
        assert_eq!(fix(&once), once);
    }
}
