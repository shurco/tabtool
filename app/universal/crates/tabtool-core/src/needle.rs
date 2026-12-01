//! A query for case-insensitive "contains", prepared once and tested against
//! many cells from any thread.

use crate::filter::folded;

/// A query for case-insensitive "contains".
///
/// Text is compared folded, like the filter's other text operators. An ASCII
/// query is matched on the UTF-8 bytes with ASCII case folding and allocates
/// nothing; any other query folds each cell.
#[derive(Debug)]
pub(crate) struct CaseInsensitiveNeedle {
    folded: String,
    is_ascii: bool,
}

impl CaseInsensitiveNeedle {
    pub(crate) fn new(query: &str) -> Self {
        Self {
            folded: folded(query),
            is_ascii: query.is_ascii(),
        }
    }

    pub(crate) fn is_found(&self, text: &str) -> bool {
        if !self.is_ascii {
            return folded(text).contains(&self.folded);
        }
        let needle = self.folded.as_bytes();
        needle.is_empty()
            || text
                .as_bytes()
                .windows(needle.len())
                .any(|window| window.eq_ignore_ascii_case(needle))
    }
}

#[cfg(test)]
mod tests {
    use super::CaseInsensitiveNeedle;

    fn found(query: &str, text: &str) -> bool {
        CaseInsensitiveNeedle::new(query).is_found(text)
    }

    #[test]
    fn needle_matches_case_insensitively() {
        assert!(found("aPP", "An Apple"));
        assert!(found("le", "apple"));
        assert!(!found("lex", "apple"));
        assert!(!found("apple", "app"));
        assert!(found("é", "CAFÉ"));
        assert!(found("Ж", "ёжик"));
        assert!(found("e", "café e"));
        assert!(!found("[", "{"));
        assert!(found("", "anything"));
    }
}
