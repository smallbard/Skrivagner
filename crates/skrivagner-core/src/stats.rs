//! Comptages en usage dans l'édition française.

use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

/// Un feuillet standard compte 1 500 signes, espaces comprises.
pub const CHARACTERS_PER_PAGE: usize = 1500;

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
pub struct Stats {
    pub words: usize,
    /// Signes espaces comprises (hors sauts de ligne).
    pub characters: usize,
    pub characters_no_spaces: usize,
    /// Feuillets standard.
    pub standard_pages: f64,
    pub paragraphs: usize,
}

impl std::ops::Add for Stats {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        let characters = self.characters + o.characters;
        Self {
            words: self.words + o.words,
            characters,
            characters_no_spaces: self.characters_no_spaces + o.characters_no_spaces,
            standard_pages: characters as f64 / CHARACTERS_PER_PAGE as f64,
            paragraphs: self.paragraphs + o.paragraphs,
        }
    }
}

/// Compte un texte Markdown en ignorant le balisage (`*`, `_`, titres…).
pub fn count(markdown: &str) -> Stats {
    let text = plain_text(markdown);
    let mut characters = 0;
    let mut no_spaces = 0;
    let mut paragraphs = 0;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        paragraphs += 1;
        for c in line.chars() {
            characters += 1;
            if !c.is_whitespace() {
                no_spaces += 1;
            }
        }
    }
    Stats {
        words: text.unicode_words().count(),
        characters,
        characters_no_spaces: no_spaces,
        standard_pages: characters as f64 / CHARACTERS_PER_PAGE as f64,
        paragraphs,
    }
}

/// Retire le balisage Markdown courant pour ne garder que le texte lu.
pub fn plain_text(markdown: &str) -> String {
    let mut output = String::with_capacity(markdown.len());
    for line in markdown.lines() {
        let l = line.trim_start();
        let l = l.trim_start_matches('#').trim_start_matches('>');
        // Séparateur de scène (`***`, `---`) : pas du texte.
        if !l.is_empty() && l.chars().all(|c| matches!(c, '*' | '-' | '_' | ' ')) {
            output.push('\n');
            continue;
        }
        let l = l.trim_start();
        output.extend(l.chars().filter(|c| !matches!(c, '*' | '_' | '`' | '\\')));
        output.push('\n');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting() {
        let s = count("# Titre\n\nL’homme *marchait*.\n\n***\n\nIl s’arrêta.");
        // « L’homme » et « s’arrêta » comptent chacun pour un mot, comme dans les traitements de texte.
        assert_eq!(s.words, 5);
        assert_eq!(s.paragraphs, 3);
        assert_eq!(
            s.characters,
            "Titre".len() + "L’homme marchait.".chars().count() + "Il s’arrêta.".chars().count()
        );
    }

    #[test]
    fn standard_pages() {
        let s = count(&"a".repeat(3000));
        assert_eq!(s.standard_pages, 2.0);
    }
}
