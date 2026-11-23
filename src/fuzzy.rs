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

    /// Compile a query pattern once so it can be reused across thousands of items.
    #[must_use]
    pub fn compile(query: &str) -> Option<Pattern> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(Pattern::parse(
                trimmed,
                CaseMatching::Smart,
                Normalization::Smart,
            ))
        }
    }

    /// Score a pre-compiled pattern against `primary` and optional `secondary` text.
    pub fn score_compiled(
        &mut self,
        pattern: Option<&Pattern>,
        primary: &str,
        secondary: &str,
    ) -> Option<MatchOutcome> {
        let Some(pattern) = pattern else {
            return Some(MatchOutcome {
                score: 0,
                indices: Vec::new(),
            });
        };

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

    /// Score a query against `primary` and optional `secondary` text.
    #[cfg(test)]
    pub fn score_pair(
        &mut self,
        query: &str,
        primary: &str,
        secondary: &str,
    ) -> Option<MatchOutcome> {
        let compiled = Self::compile(query);
        self.score_compiled(compiled.as_ref(), primary, secondary)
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
        assert_eq!(out.indices, [] as [u32; 0]);
    }

    #[test]
    fn matches_primary_with_indices() {
        let mut engine = FuzzyEngine::new();
        let out = engine.score_pair("mnrs", "src/main.rs", "").unwrap();
        assert!(out.score > 500);
        assert_ne!(out.indices, [] as [u32; 0]);
    }

    #[test]
    fn falls_back_to_secondary() {
        let mut engine = FuzzyEngine::new();
        let out = engine
            .score_pair("claude", "workspace-1", "claude working")
            .unwrap();
        assert!(out.score > 0);
        assert_eq!(out.indices, [] as [u32; 0]);
    }
}
