//! Threshold search engines over a [`Database`].
//!
//! [`Searcher`] prunes candidate strings with the measure's bounds and joins
//! the inverted postings (ScanCount-style), scoring survivors with a
//! [`Measure`]. The result sets are exact
//! w.r.t. the requested threshold: every string whose similarity is at least
//! `alpha` is returned, no fabricated ones.
//!
//! Implementation note: the join uses per-thread scratch buffers, so
//! concurrent searchers may run in parallel without synchronization.

use crate::Database;
use crate::database::{FeatureId, StringId};
use crate::extractors::FeatureExtractor;
use crate::measures::Measure;
use rayon::prelude::*;
use rustc_hash::FxHashSet;
use std::cell::RefCell;
use thiserror::Error;

/// Counter width used by [`scan_prefix`] to tally prefix-list occurrences.
trait OverlapCount: Copy + Default + PartialEq {
    /// Increments the counter by one.
    fn increment(&mut self);

    /// Widens the counter to `usize`.
    fn into_usize(self) -> usize;
}

impl OverlapCount for u16 {
    #[inline]
    fn increment(&mut self) {
        *self += 1;
    }

    #[inline]
    fn into_usize(self) -> usize {
        usize::from(self)
    }
}

impl OverlapCount for u32 {
    #[inline]
    fn increment(&mut self) {
        *self += 1;
    }

    #[inline]
    fn into_usize(self) -> usize {
        self as usize
    }
}

impl OverlapCount for usize {
    #[inline]
    fn increment(&mut self) {
        *self += 1;
    }

    #[inline]
    fn into_usize(self) -> usize {
        self
    }
}

/// Runs ScanCount over `prefix`, prunes candidates against `rest` with binary
/// search, and restores every touched entry in `counts` to zero (and clears
/// `touched`) before returning.
///
/// Callers must ensure `counts` is all zero and long enough to index every ID
/// in `prefix`, `touched` is empty, `prefix.len()` fits in `C`, and
/// `rest.len() == tau - 1`.
fn scan_prefix<C: OverlapCount>(
    counts: &mut [C],
    touched: &mut Vec<StringId>,
    prefix: &[&[StringId]],
    rest: &[&[StringId]],
    tau: usize,
) -> Vec<(StringId, usize)> {
    // ScanCount: count prefix occurrences without materialising and sorting
    // the concatenated lists. `touched` records each ID once.
    for ids in prefix {
        for &id in *ids {
            let slot = &mut counts[id];
            if *slot == C::default() {
                touched.push(id);
            }
            slot.increment();
        }
    }
    touched.sort_unstable();
    let survivors = touched
        .iter()
        .filter_map(|&id| {
            // Taking the count also restores the all-zero invariant.
            let mut count = std::mem::take(&mut counts[id]).into_usize();
            for (index, ids) in rest.iter().enumerate() {
                count += usize::from(ids.binary_search(&id).is_ok());
                // Even if every remaining list matched, tau is out of reach.
                if count + rest.len() - index - 1 < tau {
                    return None;
                }
            }
            Some((id, count))
        })
        .collect();
    touched.clear();
    survivors
}

/// Per-thread join state, reused so a query never allocates O(total strings).
#[derive(Default)]
struct Scratch {
    /// Prefix-list occurrences per string ID (`u16` suffices whenever
    /// `prefix.len() <= u16::MAX`). All zero between joins.
    counts: Vec<u16>,
    /// IDs with a non-zero count in the current join.
    touched: Vec<StringId>,
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::default();
}

#[derive(Error, Debug, PartialEq)]
/// Errors that can occur during a search.
pub enum SearchError {
    /// The threshold falls outside the valid range. Alpha must satisfy
    /// `0.0 < alpha <= 1.0`: `0.0` in effect means "return every string in
    /// the corpus", which is nearly always a mistake, so it is rejected
    /// explicitly. The payload is the rejected value.
    #[error(
        "Search threshold alpha must be between 0.0 (exclusive) and 1.0 (inclusive), but was {0}"
    )]
    InvalidThreshold(f64),
}

/// Validates that `alpha` is within the allowed `(0.0, 1.0]` threshold range.
pub(crate) fn validate_threshold(alpha: f64) -> Result<(), SearchError> {
    if !(alpha > 0.0 && alpha <= 1.0) {
        return Err(SearchError::InvalidThreshold(alpha));
    }
    Ok(())
}

/// Threshold-based search engine over a [`Database`], parameterized by a
/// [`Measure`].
///
/// A searcher does not own state beyond the borrowed database and the scoring
/// rule, so one database can service many searchers (with different measures)
/// concurrently, and each [`search`](Searcher::search)
/// / [`ranked_search`](Searcher::ranked_search) call is safe to run from
/// multiple threads at once. Very large databases may be joined in parallel
/// internally (Rayon), which stays transparent to callers.
///
/// # Example
///
/// ```
/// use std::sync::Arc;
///
/// use simstring_rust::database::HashDb;
/// use simstring_rust::extractors::CharacterNgrams;
/// use simstring_rust::measures::Cosine;
/// use simstring_rust::search::{SearchError, Searcher};
///
/// let mut db = HashDb::new(Arc::new(CharacterNgrams::new(2, "$")));
/// db.insert("hello".to_owned());
/// db.insert("help".to_owned());
/// db.insert("world".to_owned());
///
/// let searcher = Searcher::new(&db, Cosine);
///
/// // Unranked: sorted ascending, no scores.
/// assert_eq!(searcher.search("hell", 0.5)?, ["hello", "help"]);
///
/// // Ranked: sorted from most to least similar.
/// let ranked = searcher.ranked_search("hell", 0.5)?;
/// assert_eq!(ranked.first().map(|(text, _)| *text), Some("hello"));
///
/// // Alpha 0.0 is invalid, as is anything outside 0..=1.
/// assert_eq!(
///     searcher.search("hell", 0.0),
///     Err(SearchError::InvalidThreshold(0.0))
/// );
/// # Ok::<(), SearchError>(())
/// ```
pub struct Searcher<'db, M: Measure> {
    db: &'db dyn Database,
    extractor: &'db dyn FeatureExtractor,
    measure: M,
}

impl<'db, M: Measure> Searcher<'db, M> {
    /// Creates a searcher over `db` scoring candidates with `measure`. The
    /// database borrows from `db`; the searcher does not take ownership.
    pub fn new(db: &'db dyn Database, measure: M) -> Self {
        Self::with_extractor(db, db.feature_extractor(), measure)
    }

    /// Creates a searcher over `db` using an explicit query `extractor`.
    pub(crate) fn with_extractor(
        db: &'db dyn Database,
        extractor: &'db dyn FeatureExtractor,
        measure: M,
    ) -> Self {
        Self {
            db,
            extractor,
            measure,
        }
    }

    /// Returns every indexed string at least `alpha`-similar to
    /// `query_string`, sorted ascending. Scores are not part of the result;
    /// use [`ranked_search`](Searcher::ranked_search) for the sorted,
    /// scored variant.
    ///
    /// Similarity is measured by the searcher's [`Measure`], with the
    /// database's own feature extractor used on the query. `alpha` must be
    /// in `(0.0, 1.0]`; anything else is
    /// [`SearchError::InvalidThreshold`]. A query that extracts no features
    /// matches nothing. Duplicate insertions all appear in the result.
    pub fn search(&self, query_string: &str, alpha: f64) -> Result<Vec<&str>, SearchError> {
        let candidates = self.search_candidates(query_string, alpha)?;
        let mut results: Vec<_> = candidates
            .into_iter()
            .filter_map(|(id, _)| self.db.get_string(id))
            .collect();
        results.sort_unstable();
        Ok(results)
    }

    /// Returns `(string, score)` pairs sorted from the most to the least
    /// similar, ties broken ascending by string. The score is the value of
    /// the searcher's [`Measure`] for the pair, guaranteed `>= alpha`.
    ///
    /// As with [`search`](Searcher::search): `alpha` must be within
    /// `(0.0, 1.0]`, feature-less queries match nothing, and duplicates are
    /// returned per-insertion.
    pub fn ranked_search(
        &self,
        query_string: &str,
        alpha: f64,
    ) -> Result<Vec<(&str, f64)>, SearchError> {
        let candidates = self.search_candidates(query_string, alpha)?;
        let mut results: Vec<_> = candidates
            .into_iter()
            .filter_map(|(id, score)| {
                let text = self.db.get_string(id)?;
                Some((text, score))
            })
            .collect();
        results.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        Ok(results)
    }

    fn search_candidates(
        &self,
        text: &str,
        alpha: f64,
    ) -> Result<Vec<(StringId, f64)>, SearchError> {
        validate_threshold(alpha)?;
        let interner = self.db.interner();
        let mut features = Vec::new();
        // Unknown features contribute to the denominator, but never to an overlap.
        let mut unknown = FxHashSet::default();
        self.extractor.visit_features(text, &mut |feature| {
            if let Some(id) = interner.get(feature) {
                features.push(id);
            } else {
                unknown.insert(feature.to_owned());
            }
        });
        features.sort_unstable();
        features.dedup();
        Ok(self.search_for_ids(&features, features.len() + unknown.len(), alpha))
    }

    fn search_for_ids(
        &self,
        features: &[FeatureId],
        query_size: usize,
        alpha: f64,
    ) -> Vec<(StringId, f64)> {
        if features.is_empty() {
            return Vec::new();
        }
        let min = self.measure.min_feature_size(query_size, alpha);
        let max = self.measure.max_feature_size(query_size, alpha, self.db);
        let sizes = self.db.feature_sizes();
        let sizes = &sizes[sizes.partition_point(|&size| size < min)..];
        let sizes = &sizes[..sizes.partition_point(|&size| size <= max)];
        let (Some(&lo), Some(&hi)) = (sizes.first(), sizes.last()) else {
            return Vec::new();
        };
        // Gather each feature's posting lists once. Looking up every (size, feature)
        // pair instead costs a probe per pair, and most pairs miss.
        let mut hits: Vec<(usize, &[StringId])> = Vec::new();
        for &feature in features {
            self.db.visit_postings(feature, lo, hi, &mut |size, ids| {
                // Tolerate implementations that ignore the documented contract.
                if (lo..=hi).contains(&size) && !ids.is_empty() {
                    hits.push((size, ids));
                }
            });
        }
        // Group by size with a counting sort: sizes span a small range, and a comparison
        // sort of all hits costs more than the lookups it replaces.
        let mut starts = vec![0; hi - lo + 2];
        for &(size, _) in &hits {
            starts[size - lo + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut grouped: Vec<&[StringId]> = vec![&[]; hits.len()];
        let mut next = starts.clone();
        for &(size, ids) in &hits {
            grouped[next[size - lo]] = ids;
            next[size - lo] += 1;
        }
        // Shortest lists first: each join scans a prefix of its group. Sizes with fewer
        // than tau lists cannot match, so skip them before paying for the sort.
        let mut joins = Vec::new();
        for &size in sizes {
            let range = starts[size - lo]..starts[size - lo + 1];
            let tau = self
                .measure
                .minimum_common_feature_count(query_size, size, alpha)
                .max(1);
            if range.len() >= tau {
                grouped[range.clone()].sort_unstable_by_key(|ids| ids.len());
                joins.push((size, range, tau));
            }
        }
        let join = |(size, range, tau): &(usize, std::ops::Range<usize>, usize)| {
            self.overlap_join(&grouped[range.clone()], query_size, *tau, *size, alpha)
        };
        // Small joins cost less than scheduling a Rayon task. Parallelize only large
        // databases; independent callers can always search concurrently.
        if self.db.total_strings() >= 100_000 && joins.len() > 4 {
            joins.par_iter().flat_map_iter(join).collect()
        } else {
            joins.iter().flat_map(join).collect()
        }
    }

    /// `postings` holds one feature-set size's non-empty lists, shortest first.
    fn overlap_join(
        &self,
        postings: &[&[StringId]],
        query_size: usize,
        tau: usize,
        size: usize,
        alpha: f64,
    ) -> Vec<(StringId, f64)> {
        if tau == 0 || postings.len() < tau {
            return Vec::new();
        }
        // Every match must occur in this prefix: only tau - 1 lists remain outside it.
        // Missing query features cannot contribute and need not enlarge the prefix.
        let prefix_len = postings.len() - tau + 1;
        let (prefix, rest) = postings.split_at(prefix_len);
        // Only library code runs while the scratch is borrowed; the measure is called
        // afterwards, so a re-entrant or panicking measure cannot see a dirty scratch.
        let survivors: Vec<(StringId, usize)> = SCRATCH.with_borrow_mut(|scratch| {
            let Scratch { counts, touched } = scratch;
            // Lists are sorted, so their last IDs bound every counter used below.
            let max_id = prefix.iter().map(|ids| ids[ids.len() - 1]).max();
            let needed = max_id.map_or(0, |id| id + 1);
            if u16::try_from(prefix.len()).is_ok() {
                if counts.len() < needed {
                    counts.resize(needed, 0);
                }
                scan_prefix(counts, touched, prefix, rest, tau)
            } else if u32::try_from(prefix.len()).is_ok() {
                let mut wide = vec![0u32; needed];
                scan_prefix(&mut wide, touched, prefix, rest, tau)
            } else {
                let mut wide = vec![0usize; needed];
                scan_prefix(&mut wide, touched, prefix, rest, tau)
            }
        });
        survivors
            .into_iter()
            .filter_map(|(id, count)| {
                let score = self.measure.similarity_from_counts(query_size, size, count);
                (score >= alpha).then_some((id, score))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CharacterNgrams, HashDb, Overlap};
    use std::sync::Arc;

    #[test]
    fn scratch_overlap_counters_are_u16_wide() {
        let scratch = Scratch {
            counts: vec![0],
            touched: Vec::new(),
        };
        assert_eq!(
            std::mem::size_of_val(&scratch.counts[0]),
            std::mem::size_of::<u16>()
        );
        assert_eq!(std::mem::size_of_val(&scratch.counts[0]), 2);
    }

    fn assert_scan_prefix_behavior<C: OverlapCount + std::fmt::Debug>() {
        let mut counts = vec![C::default(); 10];
        let mut touched = Vec::new();

        // Prefix lists cover IDs 0, 2, 3, 5, 6, 7 (leaving 1, 4, 8, 9 untouched).
        // tau = 4, rest.len() = 3:
        // - id 0: 3 + 3 = 6 (survives)
        // - id 2: 1 + [hit, miss] -> pruned early at rest[1]
        // - id 3: 1 + [miss] -> pruned early at rest[0]
        // - id 5: 3 + 3 = 6 (survives)
        // - id 6: 1 + 3 = 4 (survives on exact tau boundary)
        // - id 7: 1 + [hit, hit, miss] -> pruned at rest[2]
        // - id 4: only in rest -> never touched
        let prefix: &[&[StringId]] = &[&[0, 2, 5, 6, 7], &[0, 3, 5], &[0, 5]];
        let rest: &[&[StringId]] = &[&[0, 2, 4, 5, 6, 7], &[0, 3, 5, 6, 7], &[0, 2, 5, 6]];

        let survivors = scan_prefix(&mut counts, &mut touched, prefix, rest, 4);
        assert_eq!(survivors, vec![(0, 6), (5, 6), (6, 4)]);
        assert!(
            counts.iter().all(|&c| c == C::default()),
            "all counts must be restored to zero, including early-pruned IDs"
        );
        assert!(touched.is_empty());

        // Reuse the same buffers to verify no stale state leaks across calls.
        let prefix2: &[&[StringId]] = &[&[2, 7], &[3, 7]];
        let rest2: &[&[StringId]] = &[&[2]];
        let survivors2 = scan_prefix(&mut counts, &mut touched, prefix2, rest2, 2);
        assert_eq!(survivors2, vec![(2, 2), (7, 2)]);
        assert!(counts.iter().all(|&c| c == C::default()));
        assert!(touched.is_empty());
    }

    #[test]
    fn scan_prefix_all_counter_widths_exact_counts_pruning_and_zero_restoration() {
        assert_scan_prefix_behavior::<u16>();
        assert_scan_prefix_behavior::<u32>();
        assert_scan_prefix_behavior::<usize>();
    }

    fn assert_scan_prefix_above_u16_max<C: OverlapCount + std::fmt::Debug>() {
        let mut counts = vec![C::default(); 4];
        let mut touched = Vec::new();

        let common: &[StringId] = &[0, 2];
        let with_pruned: &[StringId] = &[0, 1, 2];
        let mut prefix = vec![common; usize::from(u16::MAX) + 4];
        prefix.push(with_pruned); // prefix.len() == u16::MAX + 5 (65_540)
        let rest: &[&[StringId]] = &[&[0, 2], &[0]]; // tau = 3

        let survivors = scan_prefix(&mut counts, &mut touched, &prefix, rest, 3);
        let expected_base = usize::from(u16::MAX) + 5;
        assert_eq!(
            survivors,
            vec![(0, expected_base + 2), (2, expected_base + 1)]
        );
        assert!(counts.iter().all(|&c| c == C::default()));
        assert!(touched.is_empty());
    }

    #[test]
    fn scan_prefix_u16_max_boundary_and_wide_paths() {
        // Exact u16::MAX prefix length on the u16 path, both with rest empty
        // (count == u16::MAX) and with rest non-empty (count widened to usize
        // before rest, yielding count > u16::MAX without overflow).
        let mut counts = vec![0u16; 4];
        let mut touched = Vec::new();
        let common: &[StringId] = &[0, 2];
        let with_pruned: &[StringId] = &[0, 1, 2];
        let mut prefix = vec![common; usize::from(u16::MAX) - 1];
        prefix.push(with_pruned);
        assert_eq!(prefix.len(), usize::from(u16::MAX));

        let survivors_no_rest = scan_prefix(&mut counts, &mut touched, &prefix, &[], 1);
        assert_eq!(
            survivors_no_rest,
            vec![
                (0, usize::from(u16::MAX)),
                (1, 1),
                (2, usize::from(u16::MAX)),
            ]
        );
        assert!(counts.iter().all(|&c| c == 0));
        assert!(touched.is_empty());

        let rest: &[&[StringId]] = &[&[0, 2], &[0]];
        let survivors_with_rest = scan_prefix(&mut counts, &mut touched, &prefix, rest, 3);
        assert_eq!(
            survivors_with_rest,
            vec![
                (0, usize::from(u16::MAX) + 2),
                (2, usize::from(u16::MAX) + 1),
            ]
        );
        assert!(counts.iter().all(|&c| c == 0));
        assert!(touched.is_empty());

        // Prefix lengths exceeding u16::MAX on u32 and usize paths.
        assert_scan_prefix_above_u16_max::<u32>();
        assert_scan_prefix_above_u16_max::<usize>();
    }

    #[test]
    fn overlap_join_dispatches_u16_scratch_and_u32_fallback() {
        let db = HashDb::new(Arc::new(CharacterNgrams::new(2, "$")));
        let searcher = Searcher::new(&db, Overlap);

        let common: &[StringId] = &[0];
        let rare: &[StringId] = &[0, 1];

        // prefix.len() == u16::MAX -> uses SCRATCH Vec<u16> fast path.
        let n_u16 = usize::from(u16::MAX);
        let mut postings_u16 = vec![common; n_u16 - 1];
        postings_u16.push(rare);
        let hits_u16 = searcher.overlap_join(&postings_u16, n_u16, 1, n_u16, 0.5);
        assert_eq!(hits_u16, vec![(0, 1.0)]);
        SCRATCH.with_borrow(|scratch| {
            assert!(scratch.counts.iter().all(|&c| c == 0));
            assert!(scratch.touched.is_empty());
        });

        // prefix.len() == u16::MAX + 1 -> uses temporary Vec<u32> fallback path.
        let n_u32 = usize::from(u16::MAX) + 1;
        let mut postings_u32 = vec![common; n_u32 - 1];
        postings_u32.push(rare);
        let hits_u32 = searcher.overlap_join(&postings_u32, n_u32, 1, n_u32, 0.5);
        assert_eq!(hits_u32, vec![(0, 1.0)]);
        SCRATCH.with_borrow(|scratch| {
            assert!(scratch.counts.iter().all(|&c| c == 0));
            assert!(scratch.touched.is_empty());
        });
    }
}
