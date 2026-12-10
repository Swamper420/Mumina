//! Built-in word list, custom-word validation, guess matching and hint masks.

use std::sync::OnceLock;

use icu_normalizer::ComposingNormalizer;
use icu_properties::{
    CodePointMapData,
    props::{GeneralCategory, GeneralCategoryGroup},
};
use mumina_protocol::{MAX_DRAW_GUESS_CHARS, MAX_DRAW_WORD_CHARS};
use unicode_segmentation::UnicodeSegmentation;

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

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(c, '\u{200c}' | '\u{200d}')
        || GeneralCategoryGroup::Mark.contains(CodePointMapData::<GeneralCategory>::new().get(c))
}

fn is_word_cell(cell: &str) -> bool {
    cell.starts_with(char::is_alphanumeric) && cell.chars().all(is_word_char)
}

/// Lobby submissions retain the two-letter minimum.
pub fn clean_custom_word(raw: &str) -> Option<String> {
    clean_saved_word(raw)
        .filter(|word| word.chars().filter(|c| c.is_alphanumeric()).take(2).count() == 2)
}

/// Validate and tidy a saved prompt, preserving Unicode letters and combining marks.
pub fn clean_saved_word(raw: &str) -> Option<String> {
    if raw.chars().count() > MAX_DRAW_GUESS_CHARS {
        return None;
    }
    let word = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('’', "'");
    let word = ComposingNormalizer::new_nfc().normalize(&word).into_owned();
    let cells = word.graphemes(true);
    let allowed = cells.clone().count() <= MAX_DRAW_WORD_CHARS
        && cells.clone().any(is_word_cell)
        && cells
            .clone()
            .all(|cell| matches!(cell, " " | "-" | "'") || is_word_cell(cell));
    allowed.then_some(word)
}

/// Lower-case letters and digits only ("T-Shirt" and "t shirt" both become "tshirt").
pub fn compact(text: &str) -> String {
    let key: String = ComposingNormalizer::new_nfc()
        .normalize(text)
        .chars()
        .filter(|&c| is_word_char(c))
        .flat_map(char::to_lowercase)
        .collect();
    ComposingNormalizer::new_nfc().normalize(&key).into_owned()
}

/// Lower-case alphanumeric tokens, space separated and padded (" is it a cat ").
fn padded_tokens(text: &str) -> String {
    let mut out = String::from(" ");
    for token in ComposingNormalizer::new_nfc()
        .normalize(text)
        .split(|c: char| !is_word_char(c))
        .filter(|t| !t.is_empty())
    {
        out.push_str(&compact(token));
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

/// Grapheme indices of a word that hints may reveal.
pub fn hintable_positions(word: &str) -> Vec<usize> {
    word.graphemes(true)
        .enumerate()
        .filter(|(_, cell)| is_word_cell(cell))
        .map(|(i, _)| i)
        .collect()
}

/// The word with every letter/digit not in `revealed` replaced by `_`.
pub fn hint_mask(word: &str, revealed: &[usize]) -> String {
    word.graphemes(true)
        .enumerate()
        .map(|(i, cell)| {
            if is_word_cell(cell) && !revealed.contains(&i) {
                "_"
            } else {
                cell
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
        assert_eq!(clean_saved_word("猫").as_deref(), Some("猫"));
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

    #[test]
    fn multilingual_guesses_and_hints_preserve_graphemes() {
        let word = "किताब";
        assert_eq!(clean_custom_word(word).as_deref(), Some(word));
        assert_eq!(hint_mask(word, &[]), "___");
        assert_eq!(hint_mask(word, &[0]), "कि__");
        assert_eq!(match_guess("यह किताब है", word), GuessMatch::Correct);
        assert_eq!(
            match_guess("SÄHKÖ", "sa\u{308}hko\u{308}"),
            GuessMatch::Correct
        );
        assert_eq!(match_guess("かな", "がな"), GuessMatch::Wrong);
    }
}
