//! Fast fuzzy matching powered by `nucleo-matcher`.

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

/// Result of matching a query against a candidate string.
#[derive(Clone, Debug)]
pub struct MatchOutcome {
    pub score: u32,
    pub indices: Vec<u32>,
}

/// Reusable fuzzy matcher wrapping `nucleo_matcher::Matcher`.
pub struct FuzzyEngine {
    matcher: Matcher,
    buf: Vec<char>,
}

impl Default for FuzzyEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl FuzzyEngine {
    #[must_use]
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::with_capacity(256),
        }
    }

    /// Score a query against `primary` and optional `secondary` text.
    /// Returns `Some(MatchOutcome)` with indices relative to `primary` (empty if matched on secondary).
    pub fn score_pair(
        &mut self,
        query: &str,
        primary: &str,
        secondary: &str,
    ) -> Option<MatchOutcome> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Some(MatchOutcome {
                score: 0,
                indices: Vec::new(),
            });
        }

        let pattern = Pattern::parse(trimmed, CaseMatching::Smart, Normalization::Smart);
        self.buf.clear();
        let mut indices = Vec::new();
        let haystack = Utf32Str::new(primary, &mut self.buf);
        if let Some(score) = pattern.indices(haystack, &mut self.matcher, &mut indices) {
            indices.sort_unstable();
            indices.dedup();
            return Some(MatchOutcome {
                score: score.saturating_add(500),
                indices,
            });
        }

        if !secondary.is_empty() {
            self.buf.clear();
            let sec_haystack = Utf32Str::new(secondary, &mut self.buf);
            if let Some(score) = pattern.score(sec_haystack, &mut self.matcher) {
                return Some(MatchOutcome {
                    score,
                    indices: Vec::new(),
                });
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_matches_everything() {
        let mut engine = FuzzyEngine::new();
        let out = engine.score_pair("", "src/main.rs", "").unwrap();
        assert_eq!(out.score, 0);
        assert!(out.indices.is_empty());
    }

    #[test]
    fn matches_primary_with_indices() {
        let mut engine = FuzzyEngine::new();
        let out = engine.score_pair("mnrs", "src/main.rs", "").unwrap();
        assert!(out.score > 500);
        assert!(!out.indices.is_empty());
    }

    #[test]
    fn falls_back_to_secondary() {
        let mut engine = FuzzyEngine::new();
        let out = engine
            .score_pair("claude", "workspace-1", "claude working")
            .unwrap();
        assert!(out.score > 0);
        assert!(out.indices.is_empty());
    }
}
