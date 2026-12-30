// The emoji search of RustCord's apps/rustcord/src/emoji.rs, cut out unchanged.
// Required Notice: Copyright (c) 2026 VRonGitHub (https://github.com/VRonGitHub/RustCord)
// PolyForm Noncommercial License 1.0.0, see ../../LICENSE.
fn search_terms(emoji: &str) -> Option<(&'static str, &'static str)> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static MAP: OnceLock<HashMap<String, (&'static str, &'static str)>> = OnceLock::new();
    // (Looked up without variation selectors: "👍" and "👍️" are one emoji.)
    let key = |s: &str| s.chars().filter(|c| *c != '\u{FE0F}').collect::<String>();
    MAP.get_or_init(|| crate::emoji_data::SEARCH.iter().map(|(e, codes, words)| (key(e), (*codes, *words))).collect()).get(&key(emoji)).copied()
}

pub struct Search {
    /// What names are matched against: lowercase, no spaces or underscores.
    needle: String,
    /// What names are ranked by: lowercase, as typed.
    typed: String,
}

impl Search {
    /// For what's typed in the search box, one colon off each end, as
    /// Discord takes it (spaces stay: "cat " isn't the name "cat");
    /// `None` when nothing is.
    pub fn new(query: &str) -> Option<Self> {
        let q = query.strip_prefix(':').unwrap_or(query);
        let typed = q.strip_suffix(':').unwrap_or(q).to_lowercase();
        let needle: String = typed.chars().filter(|c| *c != ' ' && *c != '_').collect();
        (!typed.is_empty()).then_some(Self { needle, typed })
    }

    /// A name answers when it contains the query (underscores aside).
    pub fn matches(&self, name: &str) -> bool {
        name.to_lowercase().replace('_', "").contains(&self.needle)
    }

    /// A standard emoji answers by its name, another of its shortcodes or a
    /// word that describes it ("laugh" finds 😂).
    pub fn matches_standard(&self, emoji: &str, name: &str) -> bool {
        self.matches(name) || search_terms(emoji).is_some_and(|(codes, words)| codes.split(' ').chain(words.split(' ')).any(|w| !w.is_empty() && self.matches(w)))
    }

    /// Discord's rank for an answer: 1, plus 4 for the name itself, 2 for
    /// the query as a whole word of it ("cat" in "cat_face", "smiley_cat"
    /// or "cats"; a capital letter bounds a word too, as in Discord's check),
    /// 1 when the name starts with it; times a hundredth of how much you use
    /// the emoji (its frecency), if more than 1. Higher is better; ties go
    /// by name.
    pub fn score(&self, name: &str, frecency: Option<f64>) -> f64 {
        let lower = name.to_lowercase();
        let exact = lower == self.typed;
        let word = whole_word(&lower, &self.typed) || whole_word(name, &self.typed);
        let prefix = lower.starts_with(&self.typed);
        let base = 1.0 + if exact { 4.0 } else { 0.0 } + if word { 2.0 } else { 0.0 } + if prefix { 1.0 } else { 0.0 };
        base * frecency.map_or(1.0, |f| (f / 100.0).max(1.0))
    }
}

/// Discord's `(^|_|[A-Z])query s?([A-Z]|_|$)`: `word` (lowercase) in `name`
/// at its start or after an underscore or a capital, followed (after an
/// optional "s") by its end, an underscore or a capital.
fn whole_word(name: &str, word: &str) -> bool {
    let ends = |rest: &str| rest.is_empty() || rest.starts_with('_') || rest.starts_with(|c: char| c.is_ascii_uppercase());
    name.char_indices().any(|(i, _)| {
        let before = &name[..i];
        let starts = i == 0 || before.ends_with('_') || before.ends_with(|c: char| c.is_ascii_uppercase());
        starts && name[i..].strip_prefix(word).is_some_and(|rest| ends(rest) || rest.strip_prefix('s').is_some_and(ends))
    })
}

