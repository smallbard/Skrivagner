//! Lecture et écriture de fichiers Markdown avec un en-tête YAML :
//!
//! ```text
//! ---
//! title: La rencontre
//! ---
//! Le texte de la scène…
//! ```

use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;

use crate::error::{Error, Result};

const DELIMITER: &str = "---";

/// Sépare l'en-tête YAML du corps. Sans en-tête, renvoie `("", text)`.
pub fn split(text: &str) -> (&str, &str) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = text
        .strip_prefix("---\r\n")
        .or_else(|| text.strip_prefix("---\n"))
    else {
        return ("", text);
    };
    // Cherche une ligne contenant uniquement `---`.
    let mut line_start = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == DELIMITER {
            let header = &rest[..line_start];
            let body = &rest[line_start + line.len()..];
            return (header, body);
        }
        line_start += line.len();
    }
    // En-tête non refermé : on considère que tout est du corps.
    ("", text)
}

pub fn read<T: DeserializeOwned + Default>(text: &str, path: &Path) -> Result<(T, String)> {
    let (header, body) = split(text);
    let meta = if header.trim().is_empty() {
        T::default()
    } else {
        serde_yaml_ng::from_str(header).map_err(|e| Error::Metadata {
            path: path.to_path_buf(),
            message: e.to_string(),
        })?
    };
    Ok((meta, body.to_string()))
}

pub fn write<T: Serialize>(meta: &T, body: &str) -> Result<String> {
    let header = serde_yaml_ng::to_string(meta).map_err(|e| Error::Invalid(e.to_string()))?;
    let mut output = String::with_capacity(header.len() + body.len() + 10);
    output.push_str("---\n");
    output.push_str(&header);
    if !header.ends_with('\n') {
        output.push('\n');
    }
    output.push_str("---\n");
    output.push_str(body);
    if !body.is_empty() && !body.ends_with('\n') {
        output.push('\n');
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
    struct Meta {
        title: String,
    }

    #[test]
    fn round_trip() {
        let text = write(
            &Meta {
                title: "Été".into(),
            },
            "Il pleuvait.\n\n---\n\nFin.",
        )
        .unwrap();
        let (meta, body): (Meta, String) = read(&text, Path::new("x.md")).unwrap();
        assert_eq!(meta.title, "Été");
        assert_eq!(body, "Il pleuvait.\n\n---\n\nFin.\n");
    }

    #[test]
    fn without_header() {
        let (meta, body): (Meta, String) = read("Juste du texte", Path::new("x.md")).unwrap();
        assert_eq!(meta, Meta::default());
        assert_eq!(body, "Juste du texte");
    }

    #[test]
    fn unclosed_header() {
        assert_eq!(split("---\ntitle: x\n"), ("", "---\ntitle: x\n"));
    }
}
