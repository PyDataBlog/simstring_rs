use simstring_rust::Searcher;
use simstring_rust::database::HashDb;
use simstring_rust::extractors::{CharacterNgrams, FeatureExtractor, WordNgrams};
use simstring_rust::measures::{Cosine, Dice, ExactMatch, Jaccard, Measure, Overlap, similarity};
use std::sync::Arc;

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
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
            similarity("a b a", "b c", extractor.as_ref(), Jaccard).to_bits(),
            ranked[0].1.to_bits()
        );
    }
}
