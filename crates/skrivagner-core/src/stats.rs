//! Comptages en usage dans l'édition française.

use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

/// Un feuillet standard compte 1 500 signes, espaces comprises.
pub const SIGNES_PAR_FEUILLET: usize = 1500;

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
pub struct Statistiques {
    pub mots: usize,
    /// Signes espaces comprises (hors sauts de ligne).
    pub signes: usize,
    pub signes_sans_espaces: usize,
    pub feuillets: f64,
    pub paragraphes: usize,
}

impl std::ops::Add for Statistiques {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        let signes = self.signes + o.signes;
        Self {
            mots: self.mots + o.mots,
            signes,
            signes_sans_espaces: self.signes_sans_espaces + o.signes_sans_espaces,
            feuillets: signes as f64 / SIGNES_PAR_FEUILLET as f64,
            paragraphes: self.paragraphes + o.paragraphes,
        }
    }
}

/// Compte un texte Markdown en ignorant le balisage (`*`, `_`, titres…).
pub fn compter(markdown: &str) -> Statistiques {
    let texte = texte_brut(markdown);
    let mut signes = 0;
    let mut sans_espaces = 0;
    let mut paragraphes = 0;
    for ligne in texte.lines() {
        if ligne.trim().is_empty() {
            continue;
        }
        paragraphes += 1;
        for c in ligne.chars() {
            signes += 1;
            if !c.is_whitespace() {
                sans_espaces += 1;
            }
        }
    }
    Statistiques {
        mots: texte.unicode_words().count(),
        signes,
        signes_sans_espaces: sans_espaces,
        feuillets: signes as f64 / SIGNES_PAR_FEUILLET as f64,
        paragraphes,
    }
}

/// Retire le balisage Markdown courant pour ne garder que le texte lu.
pub fn texte_brut(markdown: &str) -> String {
    let mut sortie = String::with_capacity(markdown.len());
    for ligne in markdown.lines() {
        let l = ligne.trim_start();
        let l = l.trim_start_matches('#').trim_start_matches('>');
        // Séparateur de scène (`***`, `---`) : pas du texte.
        if !l.is_empty() && l.chars().all(|c| matches!(c, '*' | '-' | '_' | ' ')) {
            sortie.push('\n');
            continue;
        }
        let l = l.trim_start();
        sortie.extend(l.chars().filter(|c| !matches!(c, '*' | '_' | '`' | '\\')));
        sortie.push('\n');
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comptage() {
        let s = compter("# Titre\n\nL’homme *marchait*.\n\n***\n\nIl s’arrêta.");
        // « L’homme » et « s’arrêta » comptent chacun pour un mot, comme dans les traitements de texte.
        assert_eq!(s.mots, 5);
        assert_eq!(s.paragraphes, 3);
        assert_eq!(
            s.signes,
            "Titre".len() + "L’homme marchait.".chars().count() + "Il s’arrêta.".chars().count()
        );
    }

    #[test]
    fn feuillets() {
        let s = compter(&"a".repeat(3000));
        assert_eq!(s.feuillets, 2.0);
    }
}
