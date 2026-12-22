//! Repère dans le texte les éléments du roman (personnages, lieux…) par leur nom ou leurs alias.

use serde::Serialize;

use crate::projet::Fiche;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Mention {
    pub type_fiche: String,
    pub id: String,
    pub nom: String,
    pub occurrences: usize,
}

/// Les fiches mentionnées dans `texte`, par nombre d'occurrences décroissant.
///
/// La recherche respecte la casse (« Rose » le personnage n'est pas « rose » la fleur)
/// et ne s'arrête que sur des mots entiers.
pub fn detecter(texte: &str, fiches: &[Fiche]) -> Vec<Mention> {
    let mut mentions: Vec<Mention> = fiches
        .iter()
        .filter_map(|f| {
            let mut noms: Vec<&str> = std::iter::once(f.meta.nom.as_str())
                .chain(f.meta.alias.iter().map(String::as_str))
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .collect();
            // Les noms longs d'abord, pour que « Jean Valjean » ne soit pas aussi compté comme « Valjean ».
            noms.sort_by_key(|n| std::cmp::Reverse(n.len()));
            let occurrences = compter_noms(texte, &noms);
            (occurrences > 0).then(|| Mention {
                type_fiche: f.type_fiche.clone(),
                id: f.id.clone(),
                nom: f.meta.nom.clone(),
                occurrences,
            })
        })
        .collect();
    mentions.sort_by(|a, b| b.occurrences.cmp(&a.occurrences).then(a.nom.cmp(&b.nom)));
    mentions
}

/// Les mots qui composent les noms et alias des fiches (« Soazig », « Tanguy », « Kêr-Is »,
/// « Anjela » pour « carnet d’Anjela »…), en minuscules : un correcteur ne doit pas les
/// signaler comme mots inconnus.
pub fn vocabulaire(fiches: &[Fiche]) -> std::collections::HashSet<String> {
    let mut mots = std::collections::HashSet::new();
    let noms = fiches
        .iter()
        .flat_map(|f| std::iter::once(&f.meta.nom).chain(&f.meta.alias));
    for nom in noms {
        for mot in nom.split(|c: char| c.is_whitespace() || c == '\'' || c == '’') {
            let mot = mot.trim_matches(|c: char| !c.is_alphanumeric());
            // Les élisions (« d’ », « l’ ») ne sont pas des noms.
            if mot.chars().count() < 2 {
                continue;
            }
            mots.insert(mot.to_lowercase());
            // « Kêr-Is » peut aussi être découpé par le correcteur.
            if mot.contains('-') {
                mots.extend(
                    mot.split('-')
                        .filter(|m| m.chars().count() >= 2)
                        .map(str::to_lowercase),
                );
            }
        }
    }
    mots
}

fn compter_noms(texte: &str, noms: &[&str]) -> usize {
    let mut couvert = vec![false; texte.len()];
    let mut total = 0;
    for nom in noms {
        for (debut, _) in texte.match_indices(nom) {
            let fin = debut + nom.len();
            if couvert[debut..fin].iter().any(|&c| c) {
                continue;
            }
            let avant = texte[..debut].chars().next_back();
            let apres = texte[fin..].chars().next();
            if avant.is_some_and(continue_mot) || apres.is_some_and(continue_mot) {
                continue;
            }
            couvert[debut..fin].iter_mut().for_each(|c| *c = true);
            total += 1;
        }
    }
    total
}

/// L'apostrophe ne prolonge pas un mot : « d’Arthur » mentionne « Arthur ».
fn continue_mot(c: char) -> bool {
    c.is_alphanumeric() || c == '-'
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projet::MetaFiche;

    fn fiche(id: &str, nom: &str, alias: &[&str]) -> Fiche {
        Fiche {
            id: id.into(),
            type_fiche: "personnages".into(),
            meta: MetaFiche {
                nom: nom.into(),
                alias: alias.iter().map(|a| a.to_string()).collect(),
                ..Default::default()
            },
            notes: String::new(),
        }
    }

    #[test]
    fn detection() {
        let fiches = [
            fiche("jv", "Jean Valjean", &["Valjean", "M. Madeleine"]),
            fiche("rose", "Rose", &[]),
            fiche("absent", "Javert", &[]),
        ];
        let texte = "Jean Valjean entra. Valjean regarda la rose. M. Madeleine, alias l’ancien forçat, \
                     sourit à Rose. Valjeanne n'existe pas.";
        let m = detecter(texte, &fiches);
        assert_eq!(m.len(), 2);
        assert_eq!((m[0].id.as_str(), m[0].occurrences), ("jv", 3));
        assert_eq!((m[1].id.as_str(), m[1].occurrences), ("rose", 1));
    }

    #[test]
    fn apres_apostrophe() {
        let m = detecter("La maison d’Arthur.", &[fiche("a", "Arthur", &[])]);
        assert_eq!(m[0].occurrences, 1);
    }

    #[test]
    fn vocabulaire_des_fiches() {
        let v = vocabulaire(&[
            fiche("s", "Soazig Tanguy", &["Zig"]),
            fiche("k", "Kêr-Is", &[]),
            fiche("c", "carnet d’Anjela", &["le carnet"]),
        ]);
        for mot in [
            "soazig", "tanguy", "zig", "kêr-is", "kêr", "is", "anjela", "carnet",
        ] {
            assert!(v.contains(mot), "{mot} manque");
        }
        assert!(!v.contains("d"));
    }
}
