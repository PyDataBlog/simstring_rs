use crate::{
    database::{Database, HashDb, PersistenceError},
    extractors::{CharacterNgrams, ExtractorConfig, FeatureExtractor, WordNgrams},
    measures::{Cosine, Dice, ExactMatch, Jaccard, Measure, Overlap},
    search::{SearchError as RustSearchError, Searcher as RustSearcher},
};
use pyo3::create_exception;
use pyo3::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;

create_exception!(simstring_rust, SearchError, pyo3::exceptions::PyValueError);

#[derive(Clone)]
struct CustomExtractorInner {
    extractor: Arc<Py<PyAny>>,
}

impl CustomExtractorInner {
    fn new(extractor: Py<PyAny>) -> Self {
        Self {
            extractor: Arc::new(extractor),
        }
    }

    fn collect_raw_features(&self, text: &str) -> PyResult<Vec<String>> {
        let extractor = Arc::clone(&self.extractor);
        Python::attach(|py| {
            let extractor = extractor.bind(py);
            let result = extractor.call_method1("apply", (text,))?;
            let iter = result.try_iter()?;

            let mut features = Vec::new();
            for item in iter {
                let item = item?;
                features.push(item.extract::<String>()?);
            }

            Ok(features)
        })
    }

    fn apply(&self, text: &str) -> PyResult<Vec<String>> {
        let raw = self.collect_raw_features(text)?;
        let mut features = Vec::with_capacity(raw.len());
        crate::extractors::visit_counted_features(&raw, &mut |feature| {
            features.push(feature.to_owned())
        });
        Ok(features)
    }
}

// Wrapper for FeatureExtractor trait as I can't find any direct translation.
#[derive(Clone)]
enum PyFeatureExtractor {
    Character(CharacterNgrams),
    Word(WordNgrams),
    Custom(CustomExtractorInner),
}

impl FeatureExtractor for PyFeatureExtractor {
    fn persistence_config(&self) -> Option<ExtractorConfig> {
        match self {
            Self::Character(extractor) => extractor.persistence_config(),
            Self::Word(extractor) => extractor.persistence_config(),
            Self::Custom(_) => None,
        }
    }

    fn visit_features(&self, text: &str, visitor: &mut dyn FnMut(&str)) {
        match self {
            PyFeatureExtractor::Character(e) => e.visit_features(text, visitor),
            PyFeatureExtractor::Word(e) => e.visit_features(text, visitor),
            PyFeatureExtractor::Custom(e) => match e.collect_raw_features(text) {
                Ok(features) => crate::extractors::visit_counted_features(&features, visitor),
                Err(err) => {
                    Python::attach(|py| err.print(py));
                    panic!("Custom extractor apply() raised an exception");
                }
            },
        }
    }
}

#[pyclass(name = "CharacterNgrams")]
#[derive(Clone)]
struct PyCharacterNgrams(CharacterNgrams);

#[pymethods]
impl PyCharacterNgrams {
    #[new]
    fn new(n: usize, endmarker: &str) -> Self {
        Self(CharacterNgrams::new(n, endmarker))
    }

    fn apply(&self, text: &str) -> Vec<String> {
        let mut interner = lasso::Rodeo::default();
        let features = self.0.features(text, &mut interner);

        features
            .into_iter()
            .map(|spur| interner.resolve(&spur).to_string())
            .collect()
    }
}

#[pyclass(name = "WordNgrams")]
#[derive(Clone)]
struct PyWordNgrams(WordNgrams);

#[pymethods]
impl PyWordNgrams {
    #[new]
    fn new(n: usize, splitter: &str, padder: &str) -> Self {
        Self(WordNgrams::new(n, splitter, padder))
    }

    fn apply(&self, text: &str) -> Vec<String> {
        let mut interner = lasso::Rodeo::default();
        let features = self.0.features(text, &mut interner);

        features
            .into_iter()
            .map(|spur| interner.resolve(&spur).to_string())
            .collect()
    }
}

#[pyclass(name = "CustomExtractor")]
#[derive(Clone)]
struct PyCustomExtractor(CustomExtractorInner);

#[pymethods]
impl PyCustomExtractor {
    #[new]
    fn new(extractor: Py<PyAny>) -> PyResult<Self> {
        Python::attach(|py| {
            let bound = extractor.bind(py);
            if !bound.hasattr("apply")? {
                Err(pyo3::exceptions::PyTypeError::new_err(
                    "Custom extractor must provide an apply(text: str) -> Iterable[str] method",
                ))
            } else {
                Ok(Self(CustomExtractorInner::new(extractor)))
            }
        })
    }

    fn apply(&self, text: &str) -> PyResult<Vec<String>> {
        self.0.apply(text)
    }
}

// Wrapper for Measure trait
#[derive(Clone, Copy)]
enum PyMeasure {
    Cosine,
    Dice,
    ExactMatch,
    Jaccard,
    Overlap,
}

impl Measure for PyMeasure {
    fn min_feature_size(&self, query_size: usize, alpha: f64) -> usize {
        match self {
            PyMeasure::Cosine => Cosine.min_feature_size(query_size, alpha),
            PyMeasure::Dice => Dice.min_feature_size(query_size, alpha),
            PyMeasure::ExactMatch => ExactMatch.min_feature_size(query_size, alpha),
            PyMeasure::Jaccard => Jaccard.min_feature_size(query_size, alpha),
            PyMeasure::Overlap => Overlap.min_feature_size(query_size, alpha),
        }
    }

    fn max_feature_size(&self, query_size: usize, alpha: f64, db: &dyn Database) -> usize {
        match self {
            PyMeasure::Cosine => Cosine.max_feature_size(query_size, alpha, db),
            PyMeasure::Dice => Dice.max_feature_size(query_size, alpha, db),
            PyMeasure::ExactMatch => ExactMatch.max_feature_size(query_size, alpha, db),
            PyMeasure::Jaccard => Jaccard.max_feature_size(query_size, alpha, db),
            PyMeasure::Overlap => Overlap.max_feature_size(query_size, alpha, db),
        }
    }

    fn minimum_common_feature_count(&self, query_size: usize, y_size: usize, alpha: f64) -> usize {
        match self {
            PyMeasure::Cosine => Cosine.minimum_common_feature_count(query_size, y_size, alpha),
            PyMeasure::Dice => Dice.minimum_common_feature_count(query_size, y_size, alpha),
            PyMeasure::ExactMatch => {
                ExactMatch.minimum_common_feature_count(query_size, y_size, alpha)
            }
            PyMeasure::Jaccard => Jaccard.minimum_common_feature_count(query_size, y_size, alpha),
            PyMeasure::Overlap => Overlap.minimum_common_feature_count(query_size, y_size, alpha),
        }
    }

    fn similarity_from_counts(&self, x: usize, y: usize, common: usize) -> f64 {
        match self {
            PyMeasure::Cosine => Cosine.similarity_from_counts(x, y, common),
            PyMeasure::Dice => Dice.similarity_from_counts(x, y, common),
            PyMeasure::ExactMatch => ExactMatch.similarity_from_counts(x, y, common),
            PyMeasure::Jaccard => Jaccard.similarity_from_counts(x, y, common),
            PyMeasure::Overlap => Overlap.similarity_from_counts(x, y, common),
        }
    }
}

#[pyclass(name = "Cosine")]
#[derive(Clone, Copy)]
struct PyCosine;
#[pymethods]
impl PyCosine {
    #[new]
    fn new() -> Self {
        PyCosine
    }
}

#[pyclass(name = "Dice")]
#[derive(Clone, Copy)]
struct PyDice;
#[pymethods]
impl PyDice {
    #[new]
    fn new() -> Self {
        PyDice
    }
}

#[pyclass(name = "ExactMatch")]
#[derive(Clone, Copy)]
struct PyExactMatch;
#[pymethods]
impl PyExactMatch {
    #[new]
    fn new() -> Self {
        PyExactMatch
    }
}

#[pyclass(name = "Jaccard")]
#[derive(Clone, Copy)]
struct PyJaccard;
#[pymethods]
impl PyJaccard {
    #[new]
    fn new() -> Self {
        PyJaccard
    }
}

#[pyclass(name = "Overlap")]
#[derive(Clone, Copy)]
struct PyOverlap;
#[pymethods]
impl PyOverlap {
    #[new]
    fn new() -> Self {
        PyOverlap
    }
}

#[pyclass(name = "HashDb")]
struct PyHashDb {
    db: HashDb,
}

impl From<PersistenceError> for PyErr {
    fn from(error: PersistenceError) -> Self {
        match error {
            PersistenceError::Io(error) => error.into(),
            PersistenceError::UnsupportedExtractor => {
                pyo3::exceptions::PyTypeError::new_err(error.to_string())
            }
            PersistenceError::Allocation(_) => {
                pyo3::exceptions::PyMemoryError::new_err(error.to_string())
            }
            _ => pyo3::exceptions::PyValueError::new_err(error.to_string()),
        }
    }
}

fn extract_feature_extractor(extractor: &Bound<'_, PyAny>) -> PyResult<PyFeatureExtractor> {
    if let Ok(char_ngram) = extractor.extract::<PyRef<PyCharacterNgrams>>() {
        Ok(PyFeatureExtractor::Character(char_ngram.0.clone()))
    } else if let Ok(word_ngram) = extractor.extract::<PyRef<PyWordNgrams>>() {
        Ok(PyFeatureExtractor::Word(word_ngram.0.clone()))
    } else if let Ok(custom) = extractor.extract::<PyRef<PyCustomExtractor>>() {
        Ok(PyFeatureExtractor::Custom(custom.0.clone()))
    } else {
        Err(pyo3::exceptions::PyTypeError::new_err(
            "Extractor must be CharacterNgrams, WordNgrams, or CustomExtractor",
        ))
    }
}

fn extract_measure(measure: &Bound<'_, PyAny>) -> PyResult<PyMeasure> {
    if measure.is_instance_of::<PyCosine>() {
        Ok(PyMeasure::Cosine)
    } else if measure.is_instance_of::<PyDice>() {
        Ok(PyMeasure::Dice)
    } else if measure.is_instance_of::<PyExactMatch>() {
        Ok(PyMeasure::ExactMatch)
    } else if measure.is_instance_of::<PyJaccard>() {
        Ok(PyMeasure::Jaccard)
    } else if measure.is_instance_of::<PyOverlap>() {
        Ok(PyMeasure::Overlap)
    } else {
        Err(pyo3::exceptions::PyTypeError::new_err(
            "Measure must be one of Cosine, Dice, Jaccard, Overlap, ExactMatch",
        ))
    }
}

/// Computes the pairwise similarity between two strings using an explicit
/// feature extractor and similarity measure.
#[pyfunction]
#[pyo3(signature = (first, second, extractor, measure))]
fn similarity(
    py: Python<'_>,
    first: &str,
    second: &str,
    extractor: &Bound<'_, PyAny>,
    measure: &Bound<'_, PyAny>,
) -> PyResult<f64> {
    let py_extractor = extract_feature_extractor(extractor)?;
    let py_measure = extract_measure(measure)?;

    match py_extractor {
        PyFeatureExtractor::Character(extractor) => {
            Ok(py.detach(|| crate::similarity(first, second, &extractor, py_measure)))
        }
        PyFeatureExtractor::Word(extractor) => {
            Ok(py.detach(|| crate::similarity(first, second, &extractor, py_measure)))
        }
        PyFeatureExtractor::Custom(extractor) => {
            let first_raw = extractor.collect_raw_features(first)?;
            let second_raw = extractor.collect_raw_features(second)?;
            Ok(py.detach(|| {
                let mut interner = lasso::Rodeo::default();
                let mut x = Vec::with_capacity(first_raw.len());
                crate::extractors::visit_counted_features(&first_raw, &mut |feature| {
                    x.push(interner.get_or_intern(feature));
                });
                x.sort_unstable();
                x.dedup();

                let mut y = Vec::with_capacity(second_raw.len());
                crate::extractors::visit_counted_features(&second_raw, &mut |feature| {
                    y.push(interner.get_or_intern(feature));
                });
                y.sort_unstable();
                y.dedup();

                py_measure.similarity(&x, &y)
            }))
        }
    }
}

#[pymethods]
impl PyHashDb {
    #[new]
    fn new(extractor: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py_feature_extractor = extract_feature_extractor(extractor)?;
        let db = HashDb::new(Arc::new(py_feature_extractor));
        Ok(Self { db })
    }

    fn insert(&mut self, text: String) {
        self.db.insert(text);
    }

    fn clear(&mut self) {
        self.db.clear();
    }

    /// Save the full index to an existing directory, atomically replacing file_name.
    fn save_to_file(&self, py: Python<'_>, path: PathBuf, file_name: PathBuf) -> PyResult<()> {
        py.detach(|| self.db.save_to_file(path, file_name))
            .map_err(Into::into)
    }

    /// Restore a mutable database and its built-in extractor from a snapshot.
    #[staticmethod]
    fn load_from_file(py: Python<'_>, path: PathBuf, file_name: PathBuf) -> PyResult<Self> {
        let db = py.detach(|| HashDb::load_from_file(path, file_name))?;
        Ok(Self { db })
    }

    fn strings(&mut self) -> Vec<String> {
        self.db.strings.clone()
    }

    fn __len__(&self) -> usize {
        self.db.total_strings()
    }
}

#[pyclass(name = "Searcher")]
struct PySearcher {
    db: Py<PyHashDb>,
    measure: PyMeasure,
}

#[pymethods]
impl PySearcher {
    #[new]
    fn new(db: Py<PyHashDb>, measure: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py_measure = extract_measure(measure)?;
        Ok(Self {
            db,
            measure: py_measure,
        })
    }

    fn search<'py>(
        &self,
        py: Python<'py>,
        query_string: &str,
        alpha: f64,
    ) -> PyResult<Vec<String>> {
        let db_borrow = self.db.borrow(py);
        let searcher = RustSearcher::new(&db_borrow.db, self.measure);
        let results = py
            .detach(|| searcher.search(query_string, alpha))
            .map_err(|e| match e {
                RustSearchError::InvalidThreshold(val) => {
                    SearchError::new_err(format!("Invalid threshold: {val}"))
                }
            })?;
        Ok(results.into_iter().map(|s| s.to_string()).collect())
    }

    fn ranked_search<'py>(
        &self,
        py: Python<'py>,
        query_string: &str,
        alpha: f64,
    ) -> PyResult<Vec<(String, f64)>> {
        let db_borrow = self.db.borrow(py);
        let searcher = RustSearcher::new(&db_borrow.db, self.measure);
        let results = py
            .detach(|| searcher.ranked_search(query_string, alpha))
            .map_err(|e| match e {
                RustSearchError::InvalidThreshold(val) => {
                    SearchError::new_err(format!("Invalid threshold: {val}"))
                }
            })?;
        Ok(results
            .into_iter()
            .map(|(s, score)| (s.to_string(), score))
            .collect())
    }
}

#[pymodule]
fn simstring_rust(py: Python, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(similarity, m)?)?;

    // Database submodule
    let database_module = PyModule::new(py, "database")?;
    database_module.add_class::<PyHashDb>()?;
    m.add_submodule(&database_module)?;

    // Extractors submodule
    let extractors_module = PyModule::new(py, "extractors")?;
    extractors_module.add_class::<PyCharacterNgrams>()?;
    extractors_module.add_class::<PyWordNgrams>()?;
    extractors_module.add_class::<PyCustomExtractor>()?;
    m.add_submodule(&extractors_module)?;

    // Measures submodule
    let measures_module = PyModule::new(py, "measures")?;
    measures_module.add_class::<PyCosine>()?;
    measures_module.add_class::<PyDice>()?;
    measures_module.add_class::<PyJaccard>()?;
    measures_module.add_class::<PyOverlap>()?;
    measures_module.add_class::<PyExactMatch>()?;
    measures_module.add_function(wrap_pyfunction!(similarity, &measures_module)?)?;
    m.add_submodule(&measures_module)?;

    // Searcher submodule
    let searcher_module = PyModule::new(py, "searcher")?;
    searcher_module.add_class::<PySearcher>()?;
    m.add_submodule(&searcher_module)?;

    // errors submodule
    let errors_module = PyModule::new(py, "errors")?;
    errors_module.add("SearchError", py.get_type::<SearchError>())?;
    m.add_submodule(&errors_module)?;

    // Add modules to sys.modules to allow direct import
    let sys = PyModule::import(py, "sys")?;
    let modules = sys.getattr("modules")?.cast_into::<pyo3::types::PyDict>()?;
    modules.set_item("simstring_rust.database", database_module)?;
    modules.set_item("simstring_rust.extractors", extractors_module)?;
    modules.set_item("simstring_rust.measures", measures_module)?;
    modules.set_item("simstring_rust.searcher", searcher_module)?;
    modules.set_item("simstring_rust.errors", errors_module)?;

    Ok(())
}
