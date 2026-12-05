//! Fuzzy search of the materials of one class, for the dropdowns: every word of the query must be found in one
//! word of the name or id of a material, as a substring, or else as an abbreviation: its characters in order,
//! starting with the first one of that word ("rt588" finds "RT/duroid 5880", "4450" finds "RO4450F", "dur"
//! finds "duroid", "rgrs" finds "Rogers"). A query word is never put together from several words of the name, so
//! "3333" finds nothing. Results are ranked by how well the words match.

use super::{Material, MaterialClass, library};

/// Lower case, with every character that is neither a letter nor a digit turned into a space.
fn normalise(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' }).collect()
}

/// How well one query word matches one word of the text (higher is better), `None` if it does not.
fn in_word(word: &str, text_word: &str) -> Option<i32> {
    if let Some(i) = text_word.find(word) {
        // a substring; better at the start of the word, and best as the whole word
        return Some(100 + if i == 0 { 40 } else { 0 } + if text_word.len() == word.len() { 20 } else { 0 });
    }
    // an abbreviation: the characters in order, from the first one of the word; every skipped one costs
    let mut rest = text_word.chars().enumerate();
    let (mut last, mut gaps) = (0, 0);
    for (k, c) in word.chars().enumerate() {
        let (i, _) = if k == 0 {
            rest.next().filter(|&(_, t)| t == c)?
        } else {
            rest.by_ref().find(|&(_, t)| t == c)?
        };
        gaps += i.saturating_sub(last + 1);
        last = i;
    }
    Some(50 - gaps.min(49) as i32)
}

/// How well one query word matches the text: the best of its words.
fn word_score(word: &str, text: &str) -> Option<i32> {
    text.split_whitespace().filter_map(|t| in_word(word, t)).max()
}

/// How well a query matches a material, `None` if some word of the query is not found.
pub fn score(query: &str, material: &Material) -> Option<i32> {
    let text = format!("{} {}", normalise(&material.name), normalise(&material.id));
    normalise(query).split_whitespace().map(|w| word_score(w, &text)).sum()
}

/// The materials of a class among `materials` that match the query, best first (in the given order for an empty
/// query and among equal scores).
pub fn search_in<'a>(
    materials: impl IntoIterator<Item = &'a Material>,
    class: MaterialClass,
    query: &str,
) -> Vec<&'a Material> {
    let mut found: Vec<(i32, usize, &'a Material)> = materials
        .into_iter()
        .filter(|m| m.class() == class)
        .enumerate()
        .filter_map(|(k, m)| score(query, m).map(|s| (s, k, m)))
        .collect();
    found.sort_by_key(|&(s, k, _)| (-s, k));
    found.into_iter().map(|(_, _, m)| m).collect()
}

/// The materials of a class, own and built-in together, that match the query: by name (case ignored) for an
/// empty query, else best first and by name among equal matches. The order of the dropdowns and the material
/// dialog.
pub fn search_sorted<'a>(own: &'a [Material], class: MaterialClass, query: &str) -> Vec<&'a Material> {
    let mut all: Vec<&'a Material> = own.iter().chain(library()).collect();
    all.sort_by_cached_key(|m| m.name.to_lowercase());
    search_in(all, class, query)
}

/// The library materials of a class that match the query, best first.
pub fn search(class: MaterialClass, query: &str) -> Vec<&'static Material> {
    search_in(library(), class, query)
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
        search(class, q).iter().map(|m| m.id.as_str()).collect()
    }

    #[test]
    fn an_empty_query_lists_the_class_in_library_order() {
        let all: Vec<_> = super::super::of_class(Dielectric).map(|m| m.id.as_str()).collect();
        assert_eq!(ids(Dielectric, ""), all);
        assert_eq!(ids(Dielectric, "  "), all);
        assert!(custom_matches(""));
    }

    #[test]
    fn substrings_digits_and_subsequences_are_found() {
        assert_eq!(ids(Dielectric, "4450")[0], "ro4450f");
        assert_eq!(ids(Dielectric, "megtron 7 prepreg 1078")[0], "megtron7_pp1078");
        assert_eq!(ids(Dielectric, "rt588")[0], "rt5880");
        assert_eq!(ids(Dielectric, "rgrs 4003"), ["ro4003c"]);
        assert_eq!(ids(Dielectric, "dur 5880")[0], "rt5880");
        // a word is never put together from several words of the name, nor from scattered characters
        assert!(ids(Dielectric, "rogers ro 3333").is_empty());
        assert!(ids(Dielectric, "3333").is_empty());
        assert!(ids(Dielectric, "dur5880").is_empty());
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

    #[test]
    fn own_materials_are_searched_with_the_library() {
        let own = Material {
            id: "user:1".into(),
            name: "House prepreg 1080".into(),
            properties: super::super::Properties::dielectric(3.4, 0.004),
            freq_hz: None,
            source: String::new(),
        };
        let all: Vec<&Material> = std::iter::once(&own).chain(library()).collect();
        let found = search_in(all.iter().copied(), Dielectric, "prepreg 1080");
        let names: Vec<&str> = found.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "House prepreg 1080",
                "Isola FR408HR prepreg 1080, 65.5 % resin",
                "Isola 370HR prepreg 1080, 66 % resin"
            ]
        );
        assert!(search_in(all.iter().copied(), Conductor, "house").is_empty());
    }
}
