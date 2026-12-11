use std::ops::Range;

const MATCH_SCORE: u32 = 16;
const CONSECUTIVE_BONUS: u32 = 12;
const WORD_START_BONUS: u32 = 8;
const PREFIX_BONUS: u32 = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuzzyMatch {
    pub score: u32,
    pub ranges: Vec<Range<usize>>,
}

fn is_same_letter(left: char, right: char) -> bool {
    left == right || left.to_lowercase().eq(right.to_lowercase())
}

fn is_word_boundary(previous: Option<char>) -> bool {
    match previous {
        None => true,
        Some(character) => !character.is_alphanumeric(),
    }
}

fn extend(ranges: &mut Vec<Range<usize>>, range: Range<usize>) {
    match ranges.last_mut() {
        Some(last) if last.end == range.start => last.end = range.end,
        Some(_) | None => ranges.push(range),
    }
}

pub fn fuzzy_match(query: &str, text: &str) -> Option<FuzzyMatch> {
    let mut wanted = query.chars().filter(|character| !character.is_whitespace());
    let mut next = wanted.next();
    let mut found = FuzzyMatch {
        score: 0,
        ranges: Vec::new(),
    };
    let mut previous = None;
    let mut was_matched = false;
    for (offset, character) in text.char_indices() {
        let Some(target) = next else {
            break;
        };
        let is_matched = is_same_letter(character, target);
        if is_matched {
            found.score += MATCH_SCORE;
            if was_matched {
                found.score += CONSECUTIVE_BONUS;
            }
            if is_word_boundary(previous) {
                found.score += WORD_START_BONUS;
            }
            if offset == 0 {
                found.score += PREFIX_BONUS;
            }
            extend(&mut found.ranges, offset..offset + character.len_utf8());
            next = wanted.next();
        }
        was_matched = is_matched;
        previous = Some(character);
    }
    next.is_none().then_some(found)
}

#[cfg(test)]
mod tests {
    use super::fuzzy_match;

    #[test]
    fn an_empty_query_matches_everything() {
        let found = fuzzy_match("", "development").unwrap();
        assert_eq!(found.score, 0);
        assert_eq!(found.ranges, Vec::<std::ops::Range<usize>>::new());
    }

    #[test]
    fn matches_a_subsequence_without_regard_to_case() {
        let found = fuzzy_match("DVP", "development").unwrap();
        assert_eq!(found.ranges, vec![0..1, 2..3, 6..7]);
    }

    #[test]
    fn merges_adjacent_letters_into_one_range() {
        let found = fuzzy_match("fix", "hot-fix/crash").unwrap();
        assert_eq!(found.ranges, vec![4..7]);
    }

    #[test]
    fn rejects_text_missing_a_letter() {
        assert_eq!(fuzzy_match("xyz", "development"), None);
    }

    #[test]
    fn ranks_contiguous_prefixes_above_scattered_letters() {
        let prefix = fuzzy_match("main", "main").unwrap();
        let scattered = fuzzy_match("main", "my-awesome-integration").unwrap();
        assert!(prefix.score > scattered.score);
    }

    #[test]
    fn reports_byte_ranges_for_wide_characters() {
        let found = fuzzy_match("é", "café").unwrap();
        assert_eq!(found.ranges, vec![3..5]);
    }
}
