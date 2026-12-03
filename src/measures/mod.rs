mod cosine;
mod dice;
mod exact_match;
mod jaccard;
mod overlap;

use crate::database::Database;
use crate::extractors::FeatureExtractor;
use lasso::{Rodeo, Spur};

/// Must be Send + Sync to be used in parallel search.
pub trait Measure: Send + Sync {
    // Bounds round outwards in the built-in measures. Exact score
    // filtering follows the join, so floating-point rounding cannot discard a
    // boundary match (e.g. Dice 0.8 when the maximum size computes as 2.999...).
    fn min_feature_size(&self, query_size: usize, alpha: f64) -> usize;
    fn max_feature_size(&self, query_size: usize, alpha: f64, db: &dyn Database) -> usize;
    fn minimum_common_feature_count(&self, query_size: usize, y_size: usize, alpha: f64) -> usize;
    /// Scores an exact intersection of two unique feature sets.
    fn similarity_from_counts(&self, x_len: usize, y_len: usize, common: usize) -> f64;

    fn similarity(&self, x: &[Spur], y: &[Spur]) -> f64 {
        self.similarity_from_counts(x.len(), y.len(), compute_intersection_size(x, y))
    }
}

impl<M: Measure + ?Sized> Measure for &M {
    fn min_feature_size(&self, query_size: usize, alpha: f64) -> usize {
        (**self).min_feature_size(query_size, alpha)
    }
    fn max_feature_size(&self, query_size: usize, alpha: f64, db: &dyn Database) -> usize {
        (**self).max_feature_size(query_size, alpha, db)
    }
    fn minimum_common_feature_count(&self, query_size: usize, y_size: usize, alpha: f64) -> usize {
        (**self).minimum_common_feature_count(query_size, y_size, alpha)
    }
    fn similarity_from_counts(&self, x_len: usize, y_len: usize, common: usize) -> f64 {
        (**self).similarity_from_counts(x_len, y_len, common)
    }
    fn similarity(&self, x: &[Spur], y: &[Spur]) -> f64 {
        (**self).similarity(x, y)
    }
}

/// Computes the direct pairwise similarity between `first` and `second` using
/// `extractor` and `measure`.
///
/// Features are extracted, deduplicated, and scored with the same
/// [`FeatureExtractor`] and [`Measure`] implementations used during database
/// search, so scores match [`Searcher::ranked_search`](crate::Searcher::ranked_search)
/// for the same inputs.
///
/// When both strings produce empty feature sets, the result follows the
/// measure's [`Measure::similarity_from_counts`] convention (`0.0` for
/// [`Cosine`]; `1.0` for [`Dice`], [`Jaccard`], [`Overlap`], and
/// [`ExactMatch`]). When only one side is empty, all built-in measures return
/// `0.0`.
///
/// # Example
///
/// ```
/// use simstring_rust::{CharacterNgrams, Cosine, similarity};
///
/// let extractor = CharacterNgrams::new(3, "$");
/// let score = similarity("first string", "second string", &extractor, Cosine);
/// assert!((0.0..=1.0).contains(&score));
/// ```
pub fn similarity<E, M>(first: &str, second: &str, extractor: &E, measure: M) -> f64
where
    E: FeatureExtractor + ?Sized,
    M: Measure,
{
    let mut interner = Rodeo::default();
    let x = extractor.features(first, &mut interner);
    let y = extractor.features(second, &mut interner);
    measure.similarity(&x, &y)
}

// Size of the intersection of two sorted feature slices. Search never calls this (it
// counts overlaps in the join), and feature sets are short, so a scalar merge suffices.
pub(crate) fn compute_intersection_size(x: &[Spur], y: &[Spur]) -> usize {
    let (mut i, mut j, mut count) = (0, 0, 0);
    while i < x.len() && j < y.len() {
        match x[i].cmp(&y[j]) {
            std::cmp::Ordering::Equal => {
                count += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    count
}
pub use cosine::Cosine;
pub use dice::Dice;
pub use exact_match::ExactMatch;
pub use jaccard::Jaccard;
pub use overlap::Overlap;
