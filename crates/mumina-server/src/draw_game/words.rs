//! Built-in word list, custom-word validation, guess matching and hint masks.

use std::sync::OnceLock;

use mumina_protocol::MAX_DRAW_WORD_CHARS;

const BUILTIN_WORDS_TXT: &str = include_str!("words.txt");

/// The built-in words (lower case, one entry per non-comment line of `words.txt`).
pub fn builtin_words() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| {
        BUILTIN_WORDS_TXT
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect()
    })
}

/// Validate and tidy a submitted word: trimmed, inner whitespace collapsed to one space,
/// 2..=`MAX_DRAW_WORD_CHARS` characters of letters, digits, spaces, `-` and `'`, with at least
/// two letters or digits.
pub fn clean_custom_word(raw: &str) -> Option<String> {
    let word = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars = word.chars().count();
    let alnum = word.chars().filter(|c| c.is_alphanumeric()).count();
    let allowed = word
        .chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '\'');
    (allowed && (2..=MAX_DRAW_WORD_CHARS).contains(&chars) && alnum >= 2).then_some(word)
}

/// Lower-case letters and digits only ("T-Shirt" and "t shirt" both become "tshirt").
pub fn compact(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Lower-case alphanumeric tokens, space separated and padded (" is it a cat ").
fn padded_tokens(text: &str) -> String {
    let mut out = String::from(" ");
    for token in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
    {
        out.extend(token.chars().flat_map(char::to_lowercase));
        out.push(' ');
    }
    out
}

/// How a guess relates to the secret word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuessMatch {
    Correct,
    Close,
    Wrong,
}

/// Bounded Levenshtein distance over chars (returns `limit + 1` when further apart).
fn edit_distance(a: &[char], b: &[char], limit: usize) -> usize {
    if a.len().abs_diff(b.len()) > limit {
        return limit + 1;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Compare a guess with the word. A guess that contains the word as whole words also counts
/// as correct, so "is it a cat?" does not leak "cat" to everyone as a wrong guess.
pub fn match_guess(guess: &str, word: &str) -> GuessMatch {
    let g = compact(guess);
    let w = compact(word);
    if g.is_empty() || w.is_empty() {
        return GuessMatch::Wrong;
    }
    if g == w || padded_tokens(guess).contains(&padded_tokens(word)) {
        return GuessMatch::Correct;
    }
    let wc: Vec<char> = w.chars().collect();
    let limit = match wc.len() {
        0..=3 => 0,
        4..=8 => 1,
        _ => 2,
    };
    let gc: Vec<char> = g.chars().collect();
    if limit > 0 && edit_distance(&gc, &wc, limit) <= limit {
        GuessMatch::Close
    } else {
        GuessMatch::Wrong
    }
}

/// Char indices of a word that hints may reveal (letters and digits).
pub fn hintable_positions(word: &str) -> Vec<usize> {
    word.chars()
        .enumerate()
        .filter(|(_, c)| c.is_alphanumeric())
        .map(|(i, _)| i)
        .collect()
}

/// The word with every letter/digit not in `revealed` replaced by `_`.
pub fn hint_mask(word: &str, revealed: &[usize]) -> String {
    word.chars()
        .enumerate()
        .map(|(i, c)| {
            if c.is_alphanumeric() && !revealed.contains(&i) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_list_is_clean_and_unique() {
        let words = builtin_words();
        assert!(words.len() > 300);
        let mut seen = std::collections::HashSet::new();
        for w in words {
            assert_eq!(clean_custom_word(w).as_deref(), Some(*w), "{w}");
            assert_eq!(w.to_lowercase(), *w);
            assert!(seen.insert(*w), "duplicate {w}");
        }
    }

    #[test]
    fn custom_words_are_tidied_and_validated() {
        assert_eq!(
            clean_custom_word("  Rubber   Duck ").as_deref(),
            Some("Rubber Duck")
        );
        assert_eq!(clean_custom_word("T-Shirt").as_deref(), Some("T-Shirt"));
        assert_eq!(clean_custom_word("señor").as_deref(), Some("señor"));
        assert_eq!(clean_custom_word("a"), None);
        assert_eq!(clean_custom_word("--"), None);
        assert_eq!(clean_custom_word("snake_case"), None);
        assert_eq!(clean_custom_word("<script>"), None);
        assert_eq!(clean_custom_word(&"x".repeat(40)), None);
    }

    #[test]
    fn guesses_match_exactly_loosely_or_closely() {
        assert_eq!(match_guess("Ice Cream", "ice cream"), GuessMatch::Correct);
        assert_eq!(match_guess("icecream", "ice cream"), GuessMatch::Correct);
        assert_eq!(match_guess("t shirt", "T-Shirt"), GuessMatch::Correct);
        assert_eq!(match_guess("is it a cat?", "cat"), GuessMatch::Correct);
        assert_eq!(match_guess("category", "cat"), GuessMatch::Wrong);
        assert_eq!(match_guess("bat", "cat"), GuessMatch::Wrong);
        assert_eq!(match_guess("elefant", "elephant"), GuessMatch::Wrong);
        assert_eq!(match_guess("elephent", "elephant"), GuessMatch::Close);
        assert_eq!(match_guess("rocet", "rocket"), GuessMatch::Close);
        assert_eq!(
            match_guess("rollercoastr", "roller coaster"),
            GuessMatch::Close
        );
        assert_eq!(match_guess("!!", "cat"), GuessMatch::Wrong);
    }

    #[test]
    fn hint_mask_keeps_separators_and_revealed_letters() {
        assert_eq!(hint_mask("ice cream", &[]), "___ _____");
        assert_eq!(hint_mask("T-Shirt", &[0, 4]), "T-__i__");
        assert_eq!(hintable_positions("a b-c"), vec![0, 2, 4]);
    }
}
