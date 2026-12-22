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
//! L'éditeur applique les mêmes règles pendant la frappe (voir `src/lib/typographie.ts`).

pub const ESPACE_FINE: char = '\u{202F}';
pub const ESPACE_INSECABLE: char = '\u{00A0}';

fn est_espace(c: char) -> bool {
    c == ' ' || c == ESPACE_FINE || c == ESPACE_INSECABLE || c == '\t'
}

/// Corrige la typographie d'un texte (Markdown ou brut), paragraphe par paragraphe.
pub fn corriger(texte: &str) -> String {
    texte
        .split('\n')
        .map(corriger_ligne)
        .collect::<Vec<_>>()
        .join("\n")
}

fn corriger_ligne(ligne: &str) -> String {
    let ligne = tiret_de_dialogue(ligne);
    let ligne = ligne.replace("...", "…");
    let entree: Vec<char> = ligne.chars().collect();
    let mut sortie: Vec<char> = Vec::with_capacity(entree.len() + 8);
    // Guillemets : on alterne ouverture et fermeture sur la ligne,
    // en tenant compte des « » déjà présents.
    let mut guillemet_ouvert = false;

    let mut i = 0;
    while i < entree.len() {
        let c = entree[i];
        let suivant = entree.get(i + 1).copied();
        match c {
            '\'' => sortie.push('’'),
            '"' | '«' | '»' => {
                let ouvrant = match c {
                    '«' => true,
                    '»' => false,
                    _ => !guillemet_ouvert,
                };
                if ouvrant {
                    sortie.push('«');
                    sortie.push(ESPACE_INSECABLE);
                    // Saute les espaces qui suivaient le guillemet.
                    while entree.get(i + 1).is_some_and(|&c| est_espace(c)) {
                        i += 1;
                    }
                } else {
                    retirer_espaces_finales(&mut sortie);
                    sortie.push(ESPACE_INSECABLE);
                    sortie.push('»');
                }
                guillemet_ouvert = ouvrant;
            }
            ';' | '!' | '?' => {
                let precedent = sortie.last().copied();
                // Pas d'espace entre deux ponctuations (« ?! ») ni en début de ligne.
                let apres_ponctuation = matches!(precedent, Some(';' | '!' | '?' | '…'));
                if apres_ponctuation {
                    sortie.push(c);
                } else if precedent.is_some() {
                    retirer_espaces_finales(&mut sortie);
                    if !sortie.is_empty() {
                        sortie.push(ESPACE_FINE);
                    }
                    sortie.push(c);
                } else {
                    sortie.push(c);
                }
            }
            ':' => {
                let precedent = sortie.last().copied();
                let colle_avant = precedent.is_some_and(|p| !est_espace(p));
                let colle_apres = suivant.is_some_and(|s| !est_espace(s));
                // « 10:30 », « http:// » : on ne touche à rien.
                if colle_avant && colle_apres {
                    sortie.push(c);
                } else if precedent.is_some() {
                    retirer_espaces_finales(&mut sortie);
                    if !sortie.is_empty() {
                        sortie.push(ESPACE_INSECABLE);
                    }
                    sortie.push(c);
                } else {
                    sortie.push(c);
                }
            }
            _ => sortie.push(c),
        }
        i += 1;
    }
    sortie.into_iter().collect()
}

fn retirer_espaces_finales(v: &mut Vec<char>) {
    while v.last().is_some_and(|&c| est_espace(c)) {
        v.pop();
    }
}

fn tiret_de_dialogue(ligne: &str) -> String {
    let debut = ligne.len() - ligne.trim_start().len();
    let (indentation, reste) = ligne.split_at(debut);
    for prefixe in ["--", "–", "—", "-"] {
        if let Some(apres) = reste.strip_prefix(prefixe)
            && apres.starts_with(est_espace)
        {
            let apres = apres.trim_start_matches(est_espace);
            return format!("{indentation}—{ESPACE_INSECABLE}{apres}");
        }
    }
    ligne.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: char = ESPACE_FINE;
    const N: char = ESPACE_INSECABLE;

    #[test]
    fn ponctuation_haute() {
        assert_eq!(corriger("Vraiment? Oui!"), format!("Vraiment{F}? Oui{F}!"));
        assert_eq!(
            corriger("Vraiment ? Oui !"),
            format!("Vraiment{F}? Oui{F}!")
        );
        assert_eq!(corriger("Quoi?!"), format!("Quoi{F}?!"));
        assert_eq!(corriger("Il dit: non"), format!("Il dit{N}: non"));
        assert_eq!(
            corriger("à 10:30 sur http://x.fr"),
            "à 10:30 sur http://x.fr"
        );
    }

    #[test]
    fn guillemets_et_apostrophes() {
        assert_eq!(
            corriger("Il dit \"c'est fini\" puis partit."),
            format!("Il dit «{N}c’est fini{N}» puis partit.")
        );
        assert_eq!(corriger("« Bonjour »"), format!("«{N}Bonjour{N}»"));
    }

    #[test]
    fn dialogue_et_points() {
        assert_eq!(corriger("- Viens... vite."), format!("—{N}Viens… vite."));
        assert_eq!(corriger("-- Non."), format!("—{N}Non."));
        assert_eq!(
            corriger("Un mot-composé - et une incise"),
            "Un mot-composé - et une incise"
        );
    }

    #[test]
    fn idempotence() {
        let t = "- Tu viens ? demanda-t-il. \"Oui\" : c'est sûr... Quoi?!";
        let une = corriger(t);
        assert_eq!(corriger(&une), une);
    }
}
