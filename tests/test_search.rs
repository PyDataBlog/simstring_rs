use simstring_rust::database::StringId;
use simstring_rust::{
    CharacterNgrams, Cosine, Database, Dice, ExactMatch, FeatureExtractor, FeatureId,
    FeatureInterner, HashDb, Jaccard, Measure, Overlap, SearchError, Searcher,
};
use std::fmt::Write as _;
use std::sync::Arc;

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn test_cosine_search_basic() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Cosine;
    let mut db = HashDb::new(feature_extractor);

    db.insert("foo".to_string());
    db.insert("bar".to_string());
    db.insert("fooo".to_string());

    let searcher = Searcher::new(&db, measure);
    let results = searcher.ranked_search("foo", 0.8).unwrap();

    assert_eq!(results.len(), 2, "Expected 2 results");
    assert_eq!(results[0].0, "foo", "First result should be 'foo'");
    assert!(
        approx_eq(results[0].1, 1.0),
        "Score for 'foo' should be 1.0, got {}",
        results[0].1
    );
    assert_eq!(results[1].0, "fooo", "Second result should be 'fooo'");
    assert!(
        approx_eq(results[1].1, 0.8944271909999159),
        "Score for 'fooo' should be ~0.8944, got {}",
        results[1].1
    );
}

#[test]
fn test_dice_search_basic() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Dice;
    let mut db = HashDb::new(feature_extractor);

    db.insert("foo".to_string());
    db.insert("bar".to_string());
    db.insert("fooo".to_string());

    let searcher = Searcher::new(&db, measure);
    let results = searcher.ranked_search("foo", 0.8).unwrap();

    assert_eq!(results.len(), 2, "Expected 2 results");
    assert_eq!(results[0].0, "foo", "First result should be 'foo'");
    assert!(
        approx_eq(results[0].1, 1.0),
        "Score for 'foo' should be 1.0, got {}",
        results[0].1
    );
    assert_eq!(results[1].0, "fooo", "Second result should be 'fooo'");
    assert!(
        approx_eq(results[1].1, 0.8888888888888888),
        "Score for 'fooo' should be ~0.8889, got {}",
        results[1].1
    );
}

#[test]
fn test_jaccard_search_basic() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Jaccard;
    let mut db = HashDb::new(feature_extractor);

    db.insert("foo".to_string());
    db.insert("bar".to_string());
    db.insert("fooo".to_string());

    let searcher = Searcher::new(&db, measure);
    let results = searcher.ranked_search("foo", 0.8).unwrap();

    assert_eq!(results.len(), 2, "Expected 2 results");
    assert_eq!(results[0].0, "foo", "First result should be 'foo'");
    assert!(
        approx_eq(results[0].1, 1.0),
        "Score for 'foo' should be 1.0, got {}",
        results[0].1
    );
    assert_eq!(results[1].0, "fooo", "Second result should be 'fooo'");
    assert!(
        approx_eq(results[1].1, 0.8),
        "Score for 'fooo' should be 0.8, got {}",
        results[1].1
    );
}

#[test]
fn test_overlap_search_basic() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Overlap;
    let mut db = HashDb::new(feature_extractor);

    db.insert("foo".to_string());
    db.insert("bar".to_string());
    db.insert("fooo".to_string());

    let searcher = Searcher::new(&db, measure);
    let results = searcher.ranked_search("foo", 0.8).unwrap();

    assert_eq!(results.len(), 2, "Expected 2 results");
    assert_eq!(results[0].0, "foo");
    assert!(approx_eq(results[0].1, 1.0));
    assert_eq!(results[1].0, "fooo");
    assert!(approx_eq(results[1].1, 1.0));
}

#[test]
fn test_exact_match_search_basic() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = ExactMatch;
    let mut db = HashDb::new(feature_extractor);

    db.insert("foo".to_string());
    db.insert("bar".to_string());
    db.insert("fooo".to_string());

    let searcher = Searcher::new(&db, measure);

    let thresholds = [0.1, 0.5, 0.9, 1.0];
    for &threshold in &thresholds {
        let results = searcher.ranked_search("foo", threshold).unwrap();
        assert_eq!(
            results.len(),
            1,
            "Expected 1 result for threshold {threshold}"
        );
        assert_eq!(results[0].0, "foo", "Result should be 'foo'");
        assert!(
            approx_eq(results[0].1, 1.0),
            "Score for 'foo' should be 1.0, got {}",
            results[0].1
        );
    }

    let results_none = searcher.ranked_search("baz", 0.5).unwrap();
    assert!(results_none.is_empty(), "Expected no results for 'baz'");
}

#[test]
fn test_search_with_different_endmarkers_cosine() {
    let measure = Cosine;

    let fe_dollar = Arc::new(CharacterNgrams::new(2, "$"));
    let mut db_dollar = HashDb::new(fe_dollar);
    db_dollar.insert("test".to_string());
    let searcher_dollar = Searcher::new(&db_dollar, measure);
    let results_dollar = searcher_dollar.ranked_search("test", 0.8).unwrap();
    assert_eq!(results_dollar.len(), 1, "Using '$' endmarker");
    if !results_dollar.is_empty() {
        assert!(approx_eq(results_dollar[0].1, 1.0));
    }

    let fe_hash = Arc::new(CharacterNgrams::new(2, "#"));
    let mut db_hash = HashDb::new(fe_hash);
    db_hash.insert("test".to_string());
    let searcher_hash = Searcher::new(&db_hash, measure);
    let results_hash = searcher_hash.ranked_search("test", 0.8).unwrap();
    assert_eq!(results_hash.len(), 1, "Using '#' endmarker");
    if !results_hash.is_empty() {
        assert!(approx_eq(results_hash[0].1, 1.0));
    }
}

#[test]
fn test_search_with_different_ngram_sizes_cosine() {
    let measure = Cosine;
    let endmarker = "$";

    let fe_2 = Arc::new(CharacterNgrams::new(2, endmarker));
    let mut db_2 = HashDb::new(fe_2);
    db_2.insert("test".to_string());
    let searcher_2 = Searcher::new(&db_2, measure);
    let results_2 = searcher_2.ranked_search("test", 0.8).unwrap();
    assert_eq!(results_2.len(), 1, "Using n=2 ngrams");
    if !results_2.is_empty() {
        assert!(approx_eq(results_2[0].1, 1.0));
    }

    let fe_3 = Arc::new(CharacterNgrams::new(3, endmarker));
    let mut db_3 = HashDb::new(fe_3);
    db_3.insert("test".to_string());
    let searcher_3 = Searcher::new(&db_3, measure);
    let results_3 = searcher_3.ranked_search("test", 0.8).unwrap();
    assert_eq!(results_3.len(), 1, "Using n=3 ngrams");
    if !results_3.is_empty() {
        assert!(approx_eq(results_3[0].1, 1.0));
    }
}

#[test]
fn test_cosine_with_repeated_ngrams_in_query() {
    let query = "aaaa";
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Cosine;
    let mut db = HashDb::new(feature_extractor);

    db.insert("aaab".to_string());
    db.insert("bbbb".to_string());

    let searcher = Searcher::new(&db, measure);
    let results = searcher.ranked_search(query, 0.5).unwrap();

    assert_eq!(results.len(), 1, "Expected 1 result for 'aaaa' vs 'aaab'");
    assert_eq!(results[0].0, "aaab");
    assert!(
        approx_eq(results[0].1, 0.6),
        "Score for 'aaab' should be 0.6, got {}",
        results[0].1
    );
}

#[test]
fn test_unranked_search() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Cosine;
    let mut db = HashDb::new(feature_extractor);

    // Non-alphabetical order to test the sorting
    db.insert("fooo".to_string());
    db.insert("bar".to_string());
    db.insert("foo".to_string());

    let searcher = Searcher::new(&db, measure);

    let results = searcher.search("foo", 0.8).unwrap();
    /*
    The unranked search should still find the same candidates as ranked_search,
    but without scores and sorted alphabetically.
    */
    assert_eq!(results, vec!["foo", "fooo"]);

    let results_exact = searcher.search("bar", 1.0).unwrap();
    assert_eq!(results_exact, vec!["bar"]);

    let results_none = searcher.search("xyz", 0.9).unwrap();
    assert!(results_none.is_empty());

    let result_err = searcher.search("foo", -0.5);
    assert!(result_err.is_err());
    assert_eq!(result_err.unwrap_err(), SearchError::InvalidThreshold(-0.5));
}

/*
MockDatabase is a wrapper around HashDb that implements the Database trait.
It is used to test the Searcher with a database that returns None for get_string/get_features.
*/
struct MockDatabase {
    real_db: HashDb,
}

impl MockDatabase {
    fn new() -> Self {
        let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
        let mut real_db = HashDb::new(feature_extractor);
        real_db.insert("foo".to_string());
        Self { real_db }
    }
}

impl Database for MockDatabase {
    fn insert(&mut self, text: String) {
        self.real_db.insert(text);
    }

    fn clear(&mut self) {
        self.real_db.clear();
    }

    fn lookup_strings(&self, size: usize, feature: FeatureId) -> Option<&[StringId]> {
        self.real_db.lookup_strings(size, feature)
    }

    fn get_string(&self, _id: StringId) -> Option<&str> {
        // Return None to simulate a missing string, triggering the else branch in ranked_search
        None
    }

    fn get_features(&self, _id: StringId) -> Option<&[FeatureId]> {
        // Return None to simulate missing features
        None
    }

    fn feature_extractor(&self) -> &dyn FeatureExtractor {
        self.real_db.feature_extractor()
    }

    fn max_feature_len(&self) -> usize {
        self.real_db.max_feature_len()
    }

    fn interner(&self) -> &FeatureInterner {
        self.real_db.interner()
    }

    fn feature_sizes(&self) -> &[usize] {
        self.real_db.feature_sizes()
    }

    fn total_strings(&self) -> usize {
        self.real_db.total_strings()
    }
}

#[test]
fn test_empty_string_insertion_and_search() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Cosine;
    let mut db = HashDb::new(feature_extractor);

    // Insert empty string
    db.insert("".to_string());
    db.insert("foo".to_string());

    let searcher = Searcher::new(&db, measure);

    // Search for empty string
    let results = searcher.search("", 1.0).unwrap();
    assert!(results.contains(&""), "Results should contain empty string");

    // Search for something else, empty string should not be returned unless it matches
    let results_foo = searcher.search("foo", 1.0).unwrap();
    assert_eq!(
        results_foo,
        vec!["foo"],
        "Search for 'foo' should return exactly ['foo']"
    );
}

#[test]
fn test_unicode_handling() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Cosine;
    let mut db = HashDb::new(feature_extractor);

    let emoji_str = "🦀🚀";
    let cjk_str = "你好世界";
    let mixed_str = "hello world 🌍";

    db.insert(emoji_str.to_string());
    db.insert(cjk_str.to_string());
    db.insert(mixed_str.to_string());

    let searcher = Searcher::new(&db, measure);

    // Exact match search
    let results_emoji = searcher.search("🦀🚀", 1.0).unwrap();
    assert_eq!(
        results_emoji,
        vec![emoji_str],
        "Search for emoji should return exact match"
    );

    let results_cjk = searcher.search("你好世界", 1.0).unwrap();
    assert_eq!(
        results_cjk,
        vec![cjk_str],
        "Search for CJK should return exact match"
    );

    // Partial match
    let results_mixed = searcher.search("hello 🌍", 0.5).unwrap();
    assert!(
        results_mixed.contains(&mixed_str),
        "Partial match should find the mixed string"
    );
}

#[test]
fn test_ngram_size_larger_than_string() {
    let feature_extractor = Arc::new(CharacterNgrams::new(5, "$"));
    let measure = Cosine;
    let mut db = HashDb::new(feature_extractor);

    db.insert("hi".to_string());

    let searcher = Searcher::new(&db, measure);

    // Should still be able to find it with exact match
    let results = searcher.search("hi", 1.0).unwrap();
    assert_eq!(
        results,
        vec!["hi"],
        "Should find 'hi' even if n-gram size is larger than string"
    );
}

#[test]
fn test_threshold_boundaries() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Cosine;
    let mut db = HashDb::new(feature_extractor);

    db.insert("foo".to_string());
    let searcher = Searcher::new(&db, measure);

    // Threshold 1.0 (Exact match)
    let results_1 = searcher.search("foo", 1.0).unwrap();
    assert_eq!(
        results_1,
        vec!["foo"],
        "Threshold 1.0 should return exact match"
    );

    // Threshold 0.0 (Invalid)
    let err_0 = searcher.search("foo", 0.0);
    assert!(
        matches!(err_0, Err(SearchError::InvalidThreshold(0.0))),
        "Threshold 0.0 should be invalid"
    );

    // Threshold slightly above 0.0
    let results_small = searcher.search("foo", 0.0001).unwrap();
    assert_eq!(
        results_small,
        vec!["foo"],
        "Threshold slightly above 0.0 should return results"
    );

    // Threshold > 1.0 (Invalid)
    let err_large = searcher.search("foo", 1.1);
    assert!(
        matches!(err_large, Err(SearchError::InvalidThreshold(1.1))),
        "Threshold > 1.0 should be invalid"
    );
}

#[test]
fn test_no_results() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Cosine;
    let mut db = HashDb::new(feature_extractor);

    db.insert("foo".to_string());
    let searcher = Searcher::new(&db, measure);

    let results = searcher.search("bar", 0.9).unwrap();
    assert!(
        results.is_empty(),
        "Search for non-existent term should return empty results"
    );
}

#[test]
fn test_search_tau_equals_one_optimization() {
    let feature_extractor = Arc::new(CharacterNgrams::new(2, "$"));
    let measure = Overlap;
    let mut db = HashDb::new(feature_extractor);

    db.insert("foo".to_string());
    db.insert("far".to_string());

    let searcher = Searcher::new(&db, measure);

    let results = searcher.search("far", 0.1).unwrap();
    assert!(
        results.contains(&"foo"),
        "Results should contain 'foo' due to tau=1 optimization"
    );
    assert!(results.contains(&"far"), "Results should contain 'far'");
}

#[test]
fn test_ranked_search_none_handling() {
    let db = MockDatabase::new();
    let measure = Overlap;
    let searcher = Searcher::new(&db, measure);

    let results = searcher.ranked_search("foo", 0.1).unwrap();
    assert!(
        results.is_empty(),
        "Ranked search should filter out None results from DB"
    );
}

#[test]
fn test_search_candidates_empty_query() {
    let feature_extractor = Arc::new(CharacterNgrams::new(100, "")); // No markers, large n
    let measure = Overlap;
    let mut db = HashDb::new(feature_extractor);
    db.insert("foo".to_string());

    let searcher = Searcher::new(&db, measure);

    // "foo" -> len 3. n=100. features empty.
    let results = searcher.search("foo", 0.5).unwrap();
    assert!(
        results.is_empty(),
        "Search with empty query features should return empty results"
    );
}

/// Fast synthetic extractor parsing comma-separated `prefix:start..end` ranges.
/// Emits unique features like `"f0"`, `"f1"`, ..., allowing 70_000+ feature tests in milliseconds.
struct RangeExtractor;

impl RangeExtractor {
    fn parse_ranges(text: &str) -> impl Iterator<Item = (&str, usize, usize)> {
        text.split(',').filter(|s| !s.is_empty()).map(|part| {
            let (prefix, range) = part.split_once(':').expect("prefix:start..end");
            let (start, end) = range.split_once("..").expect("start..end");
            (
                prefix,
                start.parse::<usize>().expect("start"),
                end.parse::<usize>().expect("end"),
            )
        })
    }
}

impl FeatureExtractor for RangeExtractor {
    fn visit_features(&self, text: &str, visitor: &mut dyn FnMut(&str)) {
        let mut buf = String::with_capacity(16);
        for (prefix, start, end) in Self::parse_ranges(text) {
            for i in start..end {
                buf.clear();
                let _ = write!(&mut buf, "{prefix}{i}");
                visitor(&buf);
            }
        }
    }

    fn feature_count_hint(&self, text: &str) -> usize {
        Self::parse_ranges(text)
            .map(|(_, start, end)| end.saturating_sub(start))
            .sum()
    }
}

#[test]
fn test_high_feature_count_overlap_exceeding_u16_max_and_boundaries() {
    const TOTAL_FEATURES: usize = 70_000;
    const SHARED_FEATURES: usize = 66_000;
    const UNKNOWN_FEATURES: usize = 6_000;
    const QUERY_SIZE: usize = SHARED_FEATURES + UNKNOWN_FEATURES;

    let mut db = HashDb::new(Arc::new(RangeExtractor));
    let doc = format!("f:0..{TOTAL_FEATURES}");
    db.insert(doc.clone());
    assert_eq!(db.interner().len(), TOTAL_FEATURES);
    assert_eq!(db.max_feature_len(), TOTAL_FEATURES);

    // Partial overlap > u16::MAX (66_000) with 6_000 unknown features diluting denominator.
    let partial_query = format!("f:0..{SHARED_FEATURES},u:0..{UNKNOWN_FEATURES}");
    assert_eq!(
        RangeExtractor.feature_count_hint(&partial_query),
        QUERY_SIZE
    );

    fn assert_boundary<M: Measure + Copy>(
        db: &HashDb,
        doc: &str,
        query: &str,
        measure: M,
        label: &str,
    ) {
        let searcher = Searcher::new(db, measure);
        let exact = measure.similarity_from_counts(QUERY_SIZE, TOTAL_FEATURES, SHARED_FEATURES);
        assert!(exact > 0.0 && exact < 1.0, "{label}: exact={exact}");

        let at_exact = searcher.ranked_search(query, exact).unwrap();
        assert_eq!(at_exact.len(), 1, "{label} at exact");
        assert_eq!(at_exact[0].0, doc, "{label} doc");
        assert_eq!(
            at_exact[0].1.to_bits(),
            exact.to_bits(),
            "{label} exact bit equality"
        );

        let below = searcher.ranked_search(query, exact.next_down()).unwrap();
        assert_eq!(below.len(), 1, "{label} at next_down");
        assert_eq!(below[0].1.to_bits(), exact.to_bits());

        let above = searcher.ranked_search(query, exact.next_up()).unwrap();
        assert!(above.is_empty(), "{label} at next_up should be empty");
    }

    assert_boundary(&db, &doc, &partial_query, Cosine, "Cosine");
    assert_boundary(&db, &doc, &partial_query, Dice, "Dice");
    assert_boundary(&db, &doc, &partial_query, Jaccard, "Jaccard");
    assert_boundary(&db, &doc, &partial_query, Overlap, "Overlap");

    // ExactMatch: 70_000-feature exact match succeeds at 1.0 and 1.0.next_down();
    // unknown-diluted query fails at every valid threshold.
    let exact_searcher = Searcher::new(&db, ExactMatch);
    let exact_hit = exact_searcher.ranked_search(&doc, 1.0).unwrap();
    assert_eq!(exact_hit, [(doc.as_str(), 1.0)]);
    let exact_below = exact_searcher
        .ranked_search(&doc, 1.0_f64.next_down())
        .unwrap();
    assert_eq!(exact_below, [(doc.as_str(), 1.0)]);
    assert!(matches!(
        exact_searcher.ranked_search(&doc, 1.0_f64.next_up()),
        Err(SearchError::InvalidThreshold(_))
    ));
    assert!(
        exact_searcher
            .ranked_search(&partial_query, f64::MIN_POSITIVE)
            .unwrap()
            .is_empty()
    );
    let near_exact_diluted = format!("f:0..{},u:0..1", TOTAL_FEATURES - 1);
    assert!(
        exact_searcher
            .ranked_search(&near_exact_diluted, f64::MIN_POSITIVE)
            .unwrap()
            .is_empty()
    );

    // Unknown query features must not be interned into the database.
    assert_eq!(db.interner().len(), TOTAL_FEATURES);
}

/// Simple whitespace-split unique token extractor for deterministic posting layouts.
struct TokenExtractor;

impl FeatureExtractor for TokenExtractor {
    fn visit_features(&self, text: &str, visitor: &mut dyn FnMut(&str)) {
        for token in text.split_whitespace() {
            visitor(token);
        }
    }
}

#[test]
fn test_dirty_scratch_early_pruning_smaller_db_and_clear_reinsert() {
    // Construct DB1 so that query "a b c d e f" at Cosine alpha=0.8 (tau=5, size=6)
    // puts shortest lists ("a", "b") in `prefix` (len 2) and ("c", "d", "e", "f") in
    // `rest` (len 4). IDs 1, 2, 3 enter `touched` from `prefix` and are pruned early
    // inside the `rest` binary-search loop (`count + rest.len() - index - 1 < tau`).
    let mut db1 = HashDb::new(Arc::new(TokenExtractor));
    db1.insert("a b c d e f".into()); // id 0: survives (6/6)
    db1.insert("a x1 x2 x3 x4 x5".into()); // id 1: prefix count 1 -> pruned at rest[0]
    db1.insert("b y1 y2 y3 y4 y5".into()); // id 2: prefix count 1 -> pruned at rest[0]
    db1.insert("a b z1 z2 z3 z4".into()); // id 3: prefix count 2 -> pruned at rest[1]
    for i in 0..10 {
        db1.insert(format!("c d e f p{i} q{i}")); // ids 4..14: lengthens rest lists to 11
    }

    // Smaller DB2 with overlapping StringIds (0, 1, 2).
    let mut db2 = HashDb::new(Arc::new(TokenExtractor));
    db2.insert("a b c d e f".into()); // id 0
    db2.insert("a b c d e z".into()); // id 1
    db2.insert("m n o p q r".into()); // id 2

    let run = |db: &HashDb, query: &str, alpha: f64| -> Vec<(String, u64)> {
        Searcher::new(db, Cosine)
            .ranked_search(query, alpha)
            .unwrap()
            .into_iter()
            .map(|(text, score)| (text.to_owned(), score.to_bits()))
            .collect()
    };
    let fresh = |db: &HashDb, query: &str, alpha: f64| -> Vec<(String, u64)> {
        std::thread::scope(|scope| scope.spawn(|| run(db, query, alpha)).join().unwrap())
    };

    // Trigger early pruning in `rest` on this thread, then immediately query smaller DB2
    // with overlapping StringIds on the exact same thread.
    let db1_results = run(&db1, "a b c d e f", 0.8);
    assert_eq!(db1_results, fresh(&db1, "a b c d e f", 0.8));
    assert_eq!(db1_results.len(), 1);
    assert_eq!(db1_results[0].0, "a b c d e f");

    for (query, alpha) in [
        ("a b c d e f", 0.8),
        ("a b c d e z", 0.5),
        ("m n o p q r", 0.9),
        ("a b z1 z2 z3 z4", 0.2),
    ] {
        // Re-dirty on DB1 before every DB2 query.
        assert_eq!(
            run(&db1, "a b c d e f", 0.8),
            fresh(&db1, "a b c d e f", 0.8)
        );
        assert_eq!(
            run(&db2, query, alpha),
            fresh(&db2, query, alpha),
            "db2 mismatch for query={query:?} alpha={alpha}"
        );
    }

    // Clear-then-reinsert on DB1 with fewer strings reusing StringIds 0, 1, 2.
    assert_eq!(
        run(&db1, "a b c d e f", 0.8),
        fresh(&db1, "a b c d e f", 0.8)
    );
    db1.clear();
    db1.insert("a b x1 x2 x3 x4".into()); // id 0
    db1.insert("c d e f g h".into()); // id 1
    db1.insert("a b c d e f".into()); // id 2

    for (query, alpha) in [
        ("a b c d e f", 0.8),
        ("a b c d e f", 0.3),
        ("c d e f g h", 0.6),
    ] {
        assert_eq!(
            run(&db1, query, alpha),
            fresh(&db1, query, alpha),
            "cleared db1 mismatch for query={query:?} alpha={alpha}"
        );
    }
}
