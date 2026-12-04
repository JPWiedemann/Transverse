//! Fuzzy search of the materials of one class, for the dropdowns: every word of the query must be found in the
//! name or id of a material, as a substring or else as a subsequence of its letters ("rt588" finds
//! "RT/duroid 5880", "4450" finds "RO4450F"). Results are ranked by how well the words match.

use super::{Material, MaterialClass, of_class};

/// Lower case, with every character that is neither a letter nor a digit turned into a space.
fn normalise(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' }).collect()
}

/// How well one query word matches the text (higher is better), `None` if it does not.
fn word_score(word: &str, text: &str) -> Option<i32> {
    let at_word_start = |i: usize| i == 0 || text.as_bytes().get(i - 1) == Some(&b' ');
    if let Some(i) = text.find(word) {
        // a substring; better at the start of a word, and better the more of the word it covers
        let start = text[i..].find(' ').map_or(text.len(), |e| i + e);
        let whole = start - i == word.len();
        return Some(100 + if at_word_start(i) { 40 } else { 0 } + if whole { 20 } else { 0 });
    }
    // a subsequence: every gap between matched characters costs
    let mut chars = text.char_indices();
    let mut last: Option<usize> = None;
    let mut gaps = 0;
    for c in word.chars() {
        let (i, _) = chars.by_ref().find(|&(_, t)| t == c)?;
        if let Some(l) = last {
            gaps += i - l - 1;
        }
        last = Some(i);
    }
    Some(50 - gaps.min(49) as i32)
}

/// How well a query matches a material, `None` if some word of the query is not found.
pub fn score(query: &str, material: &Material) -> Option<i32> {
    let text = format!("{} {}", normalise(material.name), normalise(material.id));
    normalise(query).split_whitespace().map(|w| word_score(w, &text)).sum()
}

/// The materials of a class that match the query, best first (in library order for an empty query and among
/// equal scores).
pub fn search(class: MaterialClass, query: &str) -> Vec<&'static Material> {
    let mut found: Vec<(i32, usize, &'static Material)> =
        of_class(class).enumerate().filter_map(|(k, m)| score(query, m).map(|s| (s, k, m))).collect();
    found.sort_by_key(|&(s, k, _)| (-s, k));
    found.into_iter().map(|(_, _, m)| m).collect()
}

/// Whether "Custom" (the values as typed) matches the query: it is offered for an empty query and when the
/// query looks like the word.
pub fn custom_matches(query: &str) -> bool {
    let q = normalise(query);
    q.split_whitespace().all(|w| word_score(w, "custom").is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use MaterialClass::{Conductor, Dielectric};

    fn ids(class: MaterialClass, q: &str) -> Vec<&'static str> {
        search(class, q).iter().map(|m| m.id).collect()
    }

    #[test]
    fn an_empty_query_lists_the_class_in_library_order() {
        let all: Vec<_> = of_class(Dielectric).map(|m| m.id).collect();
        assert_eq!(ids(Dielectric, ""), all);
        assert_eq!(ids(Dielectric, "  "), all);
        assert!(custom_matches(""));
    }

    #[test]
    fn substrings_digits_and_subsequences_are_found() {
        assert_eq!(ids(Dielectric, "4450")[0], "ro4450f");
        assert_eq!(ids(Dielectric, "prepreg"), ["ro4450f"]);
        assert_eq!(ids(Dielectric, "rt588")[0], "rt5880");
        assert_eq!(ids(Dielectric, "dur5880")[0], "rt5880");
        assert_eq!(ids(Dielectric, "duroid 6010")[0], "rt6010");
        assert_eq!(ids(Dielectric, "RO4350B"), ["ro4350b"]);
        // every word has to match
        assert!(ids(Dielectric, "duroid 4350").is_empty());
        // only the class of the field
        assert!(ids(Conductor, "rogers").is_empty());
        assert_eq!(ids(Conductor, "cop"), ["copper"]);
        assert!(custom_matches("cust") && !custom_matches("rogers"));
    }

    #[test]
    fn a_whole_word_at_a_word_start_ranks_first() {
        // "3003" is a whole word of RO3003, a part of nothing else
        assert_eq!(ids(Dielectric, "ro3003")[0], "ro3003");
        // a match at the start of a word beats one inside a word
        let r = ids(Dielectric, "air");
        assert_eq!(r[0], "air");
        assert!(ids(Dielectric, "zzz").is_empty());
    }
}
