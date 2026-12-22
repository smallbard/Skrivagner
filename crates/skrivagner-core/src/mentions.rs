//! Repère dans le texte les éléments du roman (personnages, lieux…) par leur nom ou leurs alias.

use serde::Serialize;

use crate::project::Card;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Mention {
    pub card_type: String,
    pub id: String,
    pub name: String,
    pub occurrences: usize,
}

/// Les fiches mentionnées dans `text`, par nombre d'occurrences décroissant.
///
/// La recherche respecte la casse (« Rose » le personnage n'est pas « rose » la fleur)
/// et ne s'arrête que sur des mots entiers.
pub fn detect(text: &str, cards: &[Card]) -> Vec<Mention> {
    let mut mentions: Vec<Mention> = cards
        .iter()
        .filter_map(|c| {
            let mut names: Vec<&str> = std::iter::once(c.meta.name.as_str())
                .chain(c.meta.aliases.iter().map(String::as_str))
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .collect();
            // Les noms longs d'abord, pour que « Jean Valjean » ne soit pas aussi compté comme « Valjean ».
            names.sort_by_key(|n| std::cmp::Reverse(n.len()));
            let occurrences = count_names(text, &names);
            (occurrences > 0).then(|| Mention {
                card_type: c.card_type.clone(),
                id: c.id.clone(),
                name: c.meta.name.clone(),
                occurrences,
            })
        })
        .collect();
    mentions.sort_by(|a, b| b.occurrences.cmp(&a.occurrences).then(a.name.cmp(&b.name)));
    mentions
}

/// Les mots qui composent les noms et alias des fiches (« Soazig », « Tanguy », « Kêr-Is »,
/// « Anjela » pour « carnet d’Anjela »…), en minuscules : un correcteur ne doit pas les
/// signaler comme mots inconnus.
pub fn vocabulary(cards: &[Card]) -> std::collections::HashSet<String> {
    let mut words = std::collections::HashSet::new();
    let names = cards
        .iter()
        .flat_map(|c| std::iter::once(&c.meta.name).chain(&c.meta.aliases));
    for name in names {
        for word in name.split(|c: char| c.is_whitespace() || c == '\'' || c == '’') {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            // Les élisions (« d’ », « l’ ») ne sont pas des noms.
            if word.chars().count() < 2 {
                continue;
            }
            words.insert(word.to_lowercase());
            // « Kêr-Is » peut aussi être découpé par le correcteur.
            if word.contains('-') {
                words.extend(
                    word.split('-')
                        .filter(|w| w.chars().count() >= 2)
                        .map(str::to_lowercase),
                );
            }
        }
    }
    words
}

fn count_names(text: &str, names: &[&str]) -> usize {
    let mut covered = vec![false; text.len()];
    let mut total = 0;
    for name in names {
        for (start, _) in text.match_indices(name) {
            let end = start + name.len();
            if covered[start..end].iter().any(|&c| c) {
                continue;
            }
            let before = text[..start].chars().next_back();
            let after = text[end..].chars().next();
            if before.is_some_and(continues_word) || after.is_some_and(continues_word) {
                continue;
            }
            covered[start..end].iter_mut().for_each(|c| *c = true);
            total += 1;
        }
    }
    total
}

/// L'apostrophe ne prolonge pas un mot : « d’Arthur » mentionne « Arthur ».
fn continues_word(c: char) -> bool {
    c.is_alphanumeric() || c == '-'
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::CardMeta;

    fn card(id: &str, name: &str, aliases: &[&str]) -> Card {
        Card {
            id: id.into(),
            card_type: "characters".into(),
            meta: CardMeta {
                name: name.into(),
                aliases: aliases.iter().map(|a| a.to_string()).collect(),
                ..Default::default()
            },
            notes: String::new(),
        }
    }

    #[test]
    fn detection() {
        let cards = [
            card("jv", "Jean Valjean", &["Valjean", "M. Madeleine"]),
            card("rose", "Rose", &[]),
            card("absent", "Javert", &[]),
        ];
        let text = "Jean Valjean entra. Valjean regarda la rose. M. Madeleine, alias l’ancien forçat, \
                     sourit à Rose. Valjeanne n'existe pas.";
        let m = detect(text, &cards);
        assert_eq!(m.len(), 2);
        assert_eq!((m[0].id.as_str(), m[0].occurrences), ("jv", 3));
        assert_eq!((m[1].id.as_str(), m[1].occurrences), ("rose", 1));
    }

    #[test]
    fn after_apostrophe() {
        let m = detect("La maison d’Arthur.", &[card("a", "Arthur", &[])]);
        assert_eq!(m[0].occurrences, 1);
    }

    #[test]
    fn card_vocabulary() {
        let v = vocabulary(&[
            card("s", "Soazig Tanguy", &["Zig"]),
            card("k", "Kêr-Is", &[]),
            card("c", "carnet d’Anjela", &["le carnet"]),
        ]);
        for word in [
            "soazig", "tanguy", "zig", "kêr-is", "kêr", "is", "anjela", "carnet",
        ] {
            assert!(v.contains(word), "{word} manque");
        }
        assert!(!v.contains("d"));
    }
}
