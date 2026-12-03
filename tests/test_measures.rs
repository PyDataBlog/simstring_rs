use lasso::{Rodeo, Spur};
use simstring_rust::Searcher;
use simstring_rust::database::{Database, HashDb, StringId};
use simstring_rust::extractors::{CharacterNgrams, FeatureExtractor, WordNgrams};
use simstring_rust::measures::{Cosine, Dice, ExactMatch, Jaccard, Measure, Overlap, similarity};
use std::sync::Arc;

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[cfg(test)]
mod cosine_tests {
    use super::*;

    #[test]
    fn test_cosine_similarity_score() {
        let mut interner = Rodeo::default();
        let cosine = Cosine;
        let x_str: Vec<String> = ["a", "b", "c"].iter().map(|&s| s.to_string()).collect();
        let y_str: Vec<String> = ["a", "b", "d", "e"]
            .iter()
            .map(|&s| s.to_string())
            .collect();

        let x_spurs: Vec<_> = x_str.iter().map(|s| interner.get_or_intern(s)).collect();
        let y_spurs: Vec<_> = y_str.iter().map(|s| interner.get_or_intern(s)).collect();

        let score = cosine.similarity(&x_spurs, &y_spurs);
        assert!(approx_eq(score, 0.5773502691896258));

        let z_str: Vec<String> = ["a", "b", "c"].iter().map(|&s| s.to_string()).collect();
        let z_spurs: Vec<_> = z_str.iter().map(|s| interner.get_or_intern(s)).collect();
        let score_exact = cosine.similarity(&x_spurs, &z_spurs);
        assert!(approx_eq(score_exact, 1.0));
    }

    #[test]
    fn test_cosine_min_feature_size() {
        let cosine = Cosine;
        let query_size = 5;
        assert_eq!(cosine.min_feature_size(query_size, 1.0), 5);
        assert_eq!(cosine.min_feature_size(query_size, 0.5), 2);
    }

    #[test]
    fn test_cosine_max_feature_size() {
        let cosine = Cosine;
        let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
        let mut db = HashDb::new(feature_extractor);
        db.insert("123456789".to_string());
        assert_eq!(db.max_feature_len(), 10);

        let query_size = 5;
        assert_eq!(cosine.max_feature_size(query_size, 1.0, &db), 5);
        assert_eq!(cosine.max_feature_size(query_size, 0.5, &db), 10);
    }

    #[test]
    fn test_cosine_minimum_common_feature_count() {
        let cosine = Cosine;
        let query_size = 5;
        assert_eq!(cosine.minimum_common_feature_count(query_size, 5, 1.0), 5);
        assert_eq!(cosine.minimum_common_feature_count(query_size, 20, 1.0), 10);
        assert_eq!(cosine.minimum_common_feature_count(query_size, 5, 0.5), 3);
    }
}

#[cfg(test)]
mod dice_tests {
    use super::*;

    #[test]
    fn test_dice_similarity_score() {
        let mut interner = Rodeo::default();
        let dice = Dice;
        let x_str: Vec<String> = ["a", "b", "c"].iter().map(|&s| s.to_string()).collect();
        let y_str: Vec<String> = ["a", "b", "d", "e"]
            .iter()
            .map(|&s| s.to_string())
            .collect();

        let x_spurs: Vec<_> = x_str.iter().map(|s| interner.get_or_intern(s)).collect();
        let y_spurs: Vec<_> = y_str.iter().map(|s| interner.get_or_intern(s)).collect();

        let score = dice.similarity(&x_spurs, &y_spurs);
        assert!(approx_eq(score, 0.5714285714285714));
    }

    #[test]
    fn test_dice_min_feature_size() {
        let dice = Dice;
        let query_size = 5;
        assert_eq!(dice.min_feature_size(query_size, 1.0), 5);
        assert_eq!(dice.min_feature_size(query_size, 0.5), 2);
    }

    #[test]
    fn test_dice_max_feature_size() {
        let dice = Dice;
        let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
        let mut db = HashDb::new(feature_extractor);
        db.insert("123456789012345".to_string());

        let query_size = 5;
        assert_eq!(dice.max_feature_size(query_size, 1.0, &db), 5);
        assert_eq!(dice.max_feature_size(query_size, 0.5, &db), 15);
    }

    #[test]
    fn test_dice_minimum_common_feature_count() {
        let dice = Dice;
        let query_size = 5;
        assert_eq!(dice.minimum_common_feature_count(query_size, 5, 1.0), 5);
        assert_eq!(dice.minimum_common_feature_count(query_size, 5, 0.5), 3);
    }
}

#[cfg(test)]
mod exact_match_tests {
    use super::*;

    #[test]
    fn test_exact_match_similarity_score() {
        let mut interner = Rodeo::default();
        let measure = ExactMatch;

        let mut x_spurs: Vec<_> = ["a", "b", "c"]
            .iter()
            .map(|s| interner.get_or_intern(s))
            .collect();
        x_spurs.sort_unstable();
        let mut y_spurs: Vec<_> = ["c", "a", "b"]
            .iter()
            .map(|s| interner.get_or_intern(s))
            .collect(); // Same elements, different order
        y_spurs.sort_unstable();
        let z_spurs: Vec<_> = ["a", "b", "d"]
            .iter()
            .map(|s| interner.get_or_intern(s))
            .collect(); // Different elements

        assert_eq!(measure.similarity(&x_spurs, &y_spurs), 1.0);

        assert_eq!(measure.similarity(&x_spurs, &z_spurs), 0.0);
    }

    #[test]
    fn test_exact_match_size_and_overlap_bounds() {
        let measure = ExactMatch;
        let query_size = 10;

        assert_eq!(measure.min_feature_size(query_size, 0.5), query_size);
        assert_eq!(measure.min_feature_size(query_size, 1.0), query_size);

        let feature_extractor = Arc::new(CharacterNgrams::default());
        let db = HashDb::new(feature_extractor);
        assert_eq!(measure.max_feature_size(query_size, 0.5, &db), query_size);
        assert_eq!(measure.max_feature_size(query_size, 1.0, &db), query_size);

        assert_eq!(
            measure.minimum_common_feature_count(query_size, query_size, 0.5),
            query_size
        );
        assert_eq!(
            measure.minimum_common_feature_count(query_size, query_size, 1.0),
            query_size
        );
    }
}

#[cfg(test)]
mod jaccard_tests {
    use super::*;

    #[test]
    fn test_jaccard_similarity_score() {
        let mut interner = Rodeo::default();
        let measure = Jaccard;
        let x_str: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let y_str: Vec<String> = ["a", "b", "d", "e"].iter().map(|s| s.to_string()).collect();

        let x_spurs: Vec<_> = x_str.iter().map(|s| interner.get_or_intern(s)).collect();
        let y_spurs: Vec<_> = y_str.iter().map(|s| interner.get_or_intern(s)).collect();

        let score = measure.similarity(&x_spurs, &y_spurs);
        assert!(approx_eq(score, 0.4));
    }

    #[test]
    fn test_jaccard_min_feature_size() {
        let measure = Jaccard;
        let query_size = 5;
        assert_eq!(measure.min_feature_size(query_size, 1.0), 5);
        assert_eq!(measure.min_feature_size(query_size, 0.5), 3);
    }

    #[test]
    fn test_jaccard_max_feature_size() {
        let measure = Jaccard;
        let feature_extractor = Arc::new(CharacterNgrams::default());
        let mut db = HashDb::new(feature_extractor);

        db.insert("foo".to_string());
        db.insert("bar".to_string());
        db.insert("fooo".to_string());

        let query_size = 5;
        assert_eq!(measure.max_feature_size(query_size, 1.0, &db), 5);
        assert_eq!(measure.max_feature_size(query_size, 0.5, &db), 10);
    }

    #[test]
    fn test_jaccard_minimum_common_feature_count() {
        let measure = Jaccard;
        let query_size = 5;
        assert_eq!(measure.minimum_common_feature_count(query_size, 5, 1.0), 5);
        assert_eq!(measure.minimum_common_feature_count(query_size, 5, 0.5), 4);
    }
}

#[cfg(test)]
mod overlap_tests {
    use super::*;

    #[test]
    fn test_overlap_similarity_score() {
        let mut interner = Rodeo::default();
        let measure = Overlap;
        let x_spurs: Vec<_> = ["a", "b", "c"]
            .iter()
            .map(|s| interner.get_or_intern(s))
            .collect();
        let y_spurs: Vec<_> = ["a", "b", "d", "e"]
            .iter()
            .map(|s| interner.get_or_intern(s))
            .collect();

        // intersection is 2, min_len is 3. score = 2/3
        let score = measure.similarity(&x_spurs, &y_spurs);
        assert!(approx_eq(score, 2.0 / 3.0));

        let z_spurs: Vec<_> = ["a", "b", "c"]
            .iter()
            .map(|s| interner.get_or_intern(s))
            .collect();
        let score_exact = measure.similarity(&x_spurs, &z_spurs);
        assert!(approx_eq(score_exact, 1.0));
    }

    #[test]
    fn test_overlap_min_feature_size() {
        let measure = Overlap;
        let query_size = 5;
        assert_eq!(measure.min_feature_size(query_size, 1.0), 1);
        assert_eq!(measure.min_feature_size(query_size, 0.5), 1);
    }

    #[test]
    fn test_overlap_max_feature_size() {
        let measure = Overlap;
        let feature_extractor = Arc::new(CharacterNgrams::new(3, "$"));
        let mut db = HashDb::new(feature_extractor);
        db.insert("fooo".to_string()); // feature length is 6
        let query_size = 5;

        assert_eq!(measure.max_feature_size(query_size, 1.0, &db), 6);
        assert_eq!(measure.max_feature_size(query_size, 0.5, &db), 6);
    }

    #[test]
    fn test_overlap_minimum_common_feature_count() {
        let measure = Overlap;
        let query_size = 5;
        assert_eq!(measure.minimum_common_feature_count(query_size, 5, 1.0), 5);
        assert_eq!(measure.minimum_common_feature_count(query_size, 20, 1.0), 5);
        assert_eq!(measure.minimum_common_feature_count(query_size, 5, 0.5), 3);
    }
}

// --- Edge Case Tests ---

fn create_dummy_db() -> HashDb {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    HashDb::new(feature_extractor)
}

#[test]
fn test_cosine_edge_cases() {
    let measure = Cosine;
    let mut interner = Rodeo::default();
    let x = vec![interner.get_or_intern("a")];
    let empty = vec![];

    // Similarity: Empty inputs
    assert_eq!(measure.similarity(&empty, &empty), 0.0);
    assert_eq!(measure.similarity(&x, &empty), 0.0);
    assert_eq!(measure.similarity(&empty, &x), 0.0);

    // max_feature_size: alpha = 0.0
    let db = create_dummy_db();
    // Should return db.max_feature_len() (which is 0 for empty db)
    assert_eq!(measure.max_feature_size(5, 0.0, &db), 0);
}

#[test]
fn test_dice_edge_cases() {
    let measure = Dice;
    let mut interner = Rodeo::default();
    let x = vec![interner.get_or_intern("a")];
    let empty = vec![];

    // Similarity: Empty inputs
    assert_eq!(measure.similarity(&empty, &empty), 1.0);
    assert_eq!(measure.similarity(&x, &empty), 0.0);
    assert_eq!(measure.similarity(&empty, &x), 0.0);

    // min_feature_size: alpha > 2.0
    assert_eq!(measure.min_feature_size(5, 2.1), 0);

    // max_feature_size: alpha = 0.0
    let db = create_dummy_db();
    assert_eq!(measure.max_feature_size(5, 0.0, &db), 0);
}

#[test]
fn test_jaccard_edge_cases() {
    let measure = Jaccard;
    let mut interner = Rodeo::default();
    let x = vec![interner.get_or_intern("a")];
    let empty = vec![];

    // Similarity: Empty inputs
    assert_eq!(measure.similarity(&empty, &empty), 1.0);
    assert_eq!(measure.similarity(&x, &empty), 0.0);
    assert_eq!(measure.similarity(&empty, &x), 0.0);

    // minimum_common_feature_count: alpha = -1.0
    assert_eq!(measure.minimum_common_feature_count(5, 5, -1.0), 0);
}

#[test]
fn test_overlap_edge_cases() {
    let measure = Overlap;
    let mut interner = Rodeo::default();
    let x = vec![interner.get_or_intern("a")];
    let empty = vec![];

    // Similarity: Empty inputs
    assert_eq!(measure.similarity(&empty, &empty), 1.0);
    assert_eq!(measure.similarity(&x, &empty), 0.0);
    assert_eq!(measure.similarity(&empty, &x), 0.0);
}

#[test]
fn test_cosine_zero_alpha_max_feature_size() {
    let measure = Cosine;
    let db = MockDatabase;
    // When alpha is 0.0, max_feature_size should return db.max_feature_len()
    assert_eq!(measure.max_feature_size(5, 0.0, &db), 100);
}

#[test]
fn test_cosine_similarity_empty_inputs() {
    let measure = Cosine;
    let empty: &[Spur] = &[];
    let non_empty = &[Spur::default()];

    assert_eq!(measure.similarity(empty, empty), 0.0);
    assert_eq!(measure.similarity(empty, non_empty), 0.0);
    assert_eq!(measure.similarity(non_empty, empty), 0.0);
}

#[test]
fn test_dice_zero_alpha_max_feature_size() {
    let measure = Dice;
    let db = MockDatabase;
    assert_eq!(measure.max_feature_size(5, 0.0, &db), 100);
}

#[test]
fn test_dice_similarity_empty_inputs() {
    let measure = Dice;
    let empty: &[Spur] = &[];
    let non_empty = &[Spur::default()];

    // Dice: if both empty -> 1.0
    assert_eq!(measure.similarity(empty, empty), 1.0);
    // If one empty -> 0.0
    assert_eq!(measure.similarity(empty, non_empty), 0.0);
    assert_eq!(measure.similarity(non_empty, empty), 0.0);
}

#[test]
fn test_jaccard_negative_alpha_min_common_features() {
    let measure = Jaccard;
    // alpha = -1.0 returns 0
    assert_eq!(measure.minimum_common_feature_count(5, 5, -1.0), 0);
}

#[test]
fn test_jaccard_similarity_empty_inputs() {
    let measure = Jaccard;
    let empty: &[Spur] = &[];
    let non_empty = &[Spur::default()];

    // Jaccard: if both empty -> 1.0
    assert_eq!(measure.similarity(empty, empty), 1.0);
    // If one empty -> 0.0
    assert_eq!(measure.similarity(empty, non_empty), 0.0);
    assert_eq!(measure.similarity(non_empty, empty), 0.0);
}

#[test]
fn test_overlap_similarity_empty_inputs() {
    let measure = Overlap;
    let empty: &[Spur] = &[];
    let non_empty = &[Spur::default()];

    // Overlap: if both empty -> 1.0
    assert_eq!(measure.similarity(empty, empty), 1.0);
    // If one empty -> 0.0
    assert_eq!(measure.similarity(empty, non_empty), 0.0);
    assert_eq!(measure.similarity(non_empty, empty), 0.0);
}

struct MockDatabase;
impl Database for MockDatabase {
    fn insert(&mut self, _text: String) {}
    fn clear(&mut self) {}
    fn lookup_strings(&self, _size: usize, _feature: Spur) -> Option<&[StringId]> {
        None
    }
    fn get_string(&self, _id: StringId) -> Option<&str> {
        None
    }
    fn get_features(&self, _id: StringId) -> Option<&[Spur]> {
        None
    }
    fn feature_extractor(&self) -> &dyn FeatureExtractor {
        unimplemented!()
    }
    fn max_feature_len(&self) -> usize {
        100
    }
    fn interner(&self) -> &Rodeo {
        unimplemented!()
    }
    fn feature_sizes(&self) -> &[usize] {
        &[]
    }
    fn total_strings(&self) -> usize {
        0
    }
}

#[cfg(test)]
mod pairwise_similarity_tests {
    use super::*;

    #[test]
    fn test_pairwise_similarity_all_builtin_measures_character_ngrams() {
        let extractor = CharacterNgrams::new(2, "$");
        // "foo" -> {"$f1", "fo1", "oo1", "o$1"} (4)
        // "fooo" -> {"$f1", "fo1", "oo1", "oo2", "o$1"} (5), common = 4
        assert!(approx_eq(
            similarity("foo", "fooo", &extractor, Cosine),
            4.0 / (20.0_f64).sqrt()
        ));
        assert!(approx_eq(
            similarity("foo", "fooo", &extractor, Dice),
            8.0 / 9.0
        ));
        assert!(approx_eq(
            similarity("foo", "fooo", &extractor, Jaccard),
            4.0 / 5.0
        ));
        assert!(approx_eq(
            similarity("foo", "fooo", &extractor, Overlap),
            1.0
        ));
        assert_eq!(similarity("foo", "fooo", &extractor, ExactMatch), 0.0);
        assert_eq!(similarity("foo", "foo", &extractor, ExactMatch), 1.0);
    }

    #[test]
    fn test_pairwise_similarity_word_ngrams_and_reexports() {
        let extractor = WordNgrams::new(2, " ", "_");
        // "green apples" -> {"_ green1", "green apples1", "apples _1"} (3)
        // "green apples pie" -> {"_ green1", "green apples1", "apples pie1", "pie _1"} (4)
        // common = 2
        assert!(approx_eq(
            simstring_rust::similarity("green apples", "green apples pie", &extractor, Cosine),
            2.0 / (12.0_f64).sqrt()
        ));
        assert!(approx_eq(
            simstring_rust::measures::similarity(
                "green apples",
                "green apples pie",
                &extractor,
                Dice
            ),
            4.0 / 7.0
        ));
        assert!(approx_eq(
            similarity("green apples", "green apples pie", &extractor, Jaccard),
            2.0 / 5.0
        ));
        assert!(approx_eq(
            similarity("green apples", "green apples pie", &extractor, Overlap),
            2.0 / 3.0
        ));
        assert_eq!(
            similarity("green apples", "green apples", &extractor, ExactMatch),
            1.0
        );
    }

    #[test]
    fn test_pairwise_similarity_equal_disjoint_and_unicode() {
        let extractor = CharacterNgrams::new(3, "$");
        for text in ["first string", "café", "東京🍕", "aaaa"] {
            assert!(approx_eq(similarity(text, text, &extractor, Cosine), 1.0));
            assert!(approx_eq(similarity(text, text, &extractor, Dice), 1.0));
            assert!(approx_eq(similarity(text, text, &extractor, Jaccard), 1.0));
            assert!(approx_eq(similarity(text, text, &extractor, Overlap), 1.0));
            assert_eq!(similarity(text, text, &extractor, ExactMatch), 1.0);
        }

        // Completely disjoint strings share no 3-grams.
        assert_eq!(similarity("abc", "xyz", &extractor, Cosine), 0.0);
        assert_eq!(similarity("abc", "xyz", &extractor, Dice), 0.0);
        assert_eq!(similarity("abc", "xyz", &extractor, Jaccard), 0.0);
        assert_eq!(similarity("abc", "xyz", &extractor, Overlap), 0.0);
        assert_eq!(similarity("abc", "xyz", &extractor, ExactMatch), 0.0);

        // Symmetry check with Unicode.
        assert_eq!(
            similarity("東京🍕", "東京🍜", &extractor, Cosine).to_bits(),
            similarity("東京🍜", "東京🍕", &extractor, Cosine).to_bits()
        );
    }

    #[test]
    fn test_pairwise_similarity_empty_strings_and_empty_feature_sets() {
        // With padding, "" still yields one feature ("$$1").
        let padded = CharacterNgrams::new(2, "$");
        assert_eq!(similarity("", "", &padded, Cosine), 1.0);
        assert_eq!(similarity("", "", &padded, Dice), 1.0);
        assert_eq!(similarity("", "", &padded, Jaccard), 1.0);
        assert_eq!(similarity("", "", &padded, Overlap), 1.0);
        assert_eq!(similarity("", "", &padded, ExactMatch), 1.0);
        assert_eq!(similarity("", "abc", &padded, Cosine), 0.0);
        assert_eq!(similarity("abc", "", &padded, Dice), 0.0);

        // Without padding (or with n == 0), "" yields an empty feature set.
        let unpadded = CharacterNgrams::new(2, "");
        assert_eq!(similarity("", "", &unpadded, Cosine), 0.0);
        assert_eq!(similarity("", "", &unpadded, Dice), 1.0);
        assert_eq!(similarity("", "", &unpadded, Jaccard), 1.0);
        assert_eq!(similarity("", "", &unpadded, Overlap), 1.0);
        assert_eq!(similarity("", "", &unpadded, ExactMatch), 1.0);

        assert_eq!(similarity("", "ab", &unpadded, Cosine), 0.0);
        assert_eq!(similarity("ab", "", &unpadded, Dice), 0.0);
        assert_eq!(similarity("", "ab", &unpadded, Jaccard), 0.0);
        assert_eq!(similarity("ab", "", &unpadded, Overlap), 0.0);
        assert_eq!(similarity("", "ab", &unpadded, ExactMatch), 0.0);

        let zero_gram = CharacterNgrams::new(0, "$");
        assert_eq!(similarity("same", "same", &zero_gram, Cosine), 0.0);
        assert_eq!(similarity("same", "same", &zero_gram, ExactMatch), 1.0);
    }

    #[test]
    fn test_pairwise_similarity_custom_extractor_and_trait_objects() {
        struct DuplicateWordExtractor;
        impl FeatureExtractor for DuplicateWordExtractor {
            fn visit_features(&self, text: &str, visitor: &mut dyn FnMut(&str)) {
                for word in text.split_whitespace() {
                    // Emit duplicates deliberately to verify deduplication matches HashDb.
                    visitor(word);
                    visitor(word);
                }
            }
        }

        let extractor: Arc<dyn FeatureExtractor> = Arc::new(DuplicateWordExtractor);
        let measure: &dyn Measure = &Jaccard;

        // Unique sets: {"a", "b"} and {"b", "c"} -> common = 1, union = 3
        assert!(approx_eq(
            similarity("a b a", "b c", extractor.as_ref(), measure),
            1.0 / 3.0
        ));

        // Verify agreement with Searcher::ranked_search.
        let mut db = HashDb::new(Arc::clone(&extractor));
        db.insert("b c".to_string());
        let searcher = Searcher::new(&db, Jaccard);
        let ranked = searcher.ranked_search("a b a", 0.1).unwrap();
        assert_eq!(ranked.len(), 1);
        assert_eq!(
            similarity("a b a", "b c", extractor.as_ref(), &Jaccard).to_bits(),
            ranked[0].1.to_bits()
        );
    }
}
