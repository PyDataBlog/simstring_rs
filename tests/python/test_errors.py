from concurrent.futures import ThreadPoolExecutor
import math
import pytest

from simstring_rust import similarity
from simstring_rust.database import HashDb
from simstring_rust.errors import SearchError
from simstring_rust.extractors import CustomExtractor
from simstring_rust.measures import Cosine
from simstring_rust.searcher import Searcher


LEAKED_PREFIX = "__leaked_bad_prefix__"


class CustomDomainError(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code


class CallbackFailingExtractor:
    def __init__(self, fail_on, exc_cls=ValueError, message="callback failed"):
        self.fail_on = fail_on
        self.exc_cls = exc_cls
        self.message = message
        self.calls = 0

    def apply(self, text):
        self.calls += 1
        if text == self.fail_on:
            raise self.exc_cls(f"{self.message}: {text}")
        return text.split()


class MidIteratorFailingExtractor:
    def __init__(self, fail_on, exc_cls=RuntimeError, message="iterator failed"):
        self.fail_on = fail_on
        self.exc_cls = exc_cls
        self.message = message

    def apply(self, text):
        def gen():
            if text == self.fail_on:
                yield LEAKED_PREFIX
                raise self.exc_cls(f"{self.message}: {text}")
            yield from text.split()

        return gen()


FAILING_CASES = [
    (CallbackFailingExtractor, ValueError),
    (CallbackFailingExtractor, RuntimeError),
    (MidIteratorFailingExtractor, ValueError),
    (MidIteratorFailingExtractor, RuntimeError),
]


def test_custom_extractor_missing_or_non_callable_apply():
    class MissingApply:
        pass

    class NonCallableApply:
        apply = 123

    for bad in (MissingApply(), NonCallableApply()):
        with pytest.raises(TypeError, match="Custom extractor must provide an apply"):
            CustomExtractor(bad)


def test_mutated_non_callable_apply_propagates_type_error():
    class MutableExtractor:
        def apply(self, text):
            return text.split()

    inner = MutableExtractor()
    extractor = CustomExtractor(inner)
    db = HashDb(extractor)
    db.insert("alpha beta")
    searcher = Searcher(db, Cosine())

    inner.apply = 123  # type: ignore[assignment]

    for fn in (
        lambda: extractor.apply("alpha"),
        lambda: db.insert("gamma"),
        lambda: searcher.search("alpha", 0.5),
        lambda: searcher.ranked_search("alpha", 0.5),
        lambda: similarity("alpha", "beta", extractor=extractor, measure=Cosine()),
    ):
        with pytest.raises(TypeError):
            fn()

    assert len(db) == 1
    assert db.strings() == ["alpha beta"]


def test_custom_extractor_apply_propagates_exceptions():
    cb_ext = CustomExtractor(CallbackFailingExtractor("bad", ValueError, "boom"))
    with pytest.raises(ValueError, match="boom: bad"):
        cb_ext.apply("bad")

    iter_ext = CustomExtractor(MidIteratorFailingExtractor("bad", RuntimeError, "mid"))
    with pytest.raises(RuntimeError, match="mid: bad"):
        iter_ext.apply("bad")


def test_custom_exception_subclass_and_chaining_preserved_across_apis():
    class ChainedFailingExtractor:
        def apply(self, text):
            if text == "bad":
                try:
                    raise KeyError("root cause")
                except KeyError as cause:
                    raise CustomDomainError(42, "domain failure") from cause
            return text.split()

    extractor = CustomExtractor(ChainedFailingExtractor())
    db = HashDb(extractor)
    db.insert("alpha beta")
    searcher = Searcher(db, Cosine())

    for fn in (
        lambda: extractor.apply("bad"),
        lambda: db.insert("bad"),
        lambda: searcher.search("bad", 0.5),
        lambda: searcher.ranked_search("bad", 0.5),
        lambda: similarity("bad", "good", extractor=extractor, measure=Cosine()),
        lambda: similarity("good", "bad", extractor=extractor, measure=Cosine()),
    ):
        with pytest.raises(CustomDomainError, match="domain failure") as exc_info:
            fn()
        exc = exc_info.value
        assert type(exc) is CustomDomainError
        assert isinstance(exc, Exception)
        assert exc.code == 42
        assert type(exc.__cause__) is KeyError
        assert exc.__cause__.args == ("root cause",)


@pytest.mark.parametrize(("extractor_cls", "exc_cls"), FAILING_CASES)
def test_insert_propagates_exception_without_mutating_db(extractor_cls, exc_cls):
    extractor = CustomExtractor(extractor_cls("bad", exc_cls, "insert failed"))
    db = HashDb(extractor)
    db.insert("alpha beta")
    searcher = Searcher(db, Cosine())

    with pytest.raises(exc_cls, match="insert failed: bad"):
        db.insert("bad")

    # Database must be completely unchanged: no partial string or posting inserted.
    assert len(db) == 1
    assert db.strings() == ["alpha beta"]
    assert searcher.search("alpha beta", 1.0) == ["alpha beta"]
    assert searcher.search(LEAKED_PREFIX, 0.01) == []

    # Subsequent valid inserts, clear, and re-inserts continue working normally.
    db.insert("gamma delta")
    assert len(db) == 2
    assert db.strings() == ["alpha beta", "gamma delta"]
    assert searcher.search("gamma delta", 1.0) == ["gamma delta"]

    db.clear()
    assert len(db) == 0
    db.insert("alpha beta")
    assert searcher.search("alpha beta", 1.0) == ["alpha beta"]


@pytest.mark.parametrize(("extractor_cls", "exc_cls"), FAILING_CASES)
def test_insert_failure_on_empty_db_leaves_db_empty(extractor_cls, exc_cls):
    extractor = CustomExtractor(extractor_cls("bad", exc_cls, "empty db fail"))
    db = HashDb(extractor)
    searcher = Searcher(db, Cosine())

    with pytest.raises(exc_cls, match="empty db fail: bad"):
        db.insert("bad")

    assert len(db) == 0
    assert db.strings() == []
    assert searcher.search(LEAKED_PREFIX, 0.01) == []


@pytest.mark.parametrize(("extractor_cls", "exc_cls"), FAILING_CASES)
def test_search_and_ranked_search_propagate_exceptions(extractor_cls, exc_cls):
    extractor = CustomExtractor(extractor_cls("bad", exc_cls, "search failed"))
    db = HashDb(extractor)
    db.insert("alpha beta")
    searcher = Searcher(db, Cosine())

    with pytest.raises(exc_cls, match="search failed: bad"):
        searcher.search("bad", 0.5)

    with pytest.raises(exc_cls, match="search failed: bad"):
        searcher.ranked_search("bad", 0.5)

    # Searcher and DB remain healthy after errors.
    assert searcher.search("alpha beta", 1.0) == ["alpha beta"]
    assert searcher.ranked_search("alpha beta", 1.0) == [("alpha beta", 1.0)]


@pytest.mark.parametrize("alpha", [0.0, -0.5, 1.5, math.nan, math.inf, -math.inf])
def test_invalid_threshold_takes_precedence_over_failing_custom_extractor(alpha):
    inner = CallbackFailingExtractor("bad", RuntimeError, "boom")
    db = HashDb(CustomExtractor(inner))
    searcher = Searcher(db, Cosine())

    with pytest.raises(SearchError):
        searcher.search("bad", alpha)

    with pytest.raises(SearchError):
        searcher.ranked_search("bad", alpha)

    assert inner.calls == 0


@pytest.mark.parametrize(("extractor_cls", "exc_cls"), FAILING_CASES)
def test_similarity_propagates_exceptions_for_both_arguments(extractor_cls, exc_cls):
    extractor = CustomExtractor(extractor_cls("bad", exc_cls, "sim failed"))

    with pytest.raises(exc_cls, match="sim failed: bad"):
        similarity("bad", "good", extractor=extractor, measure=Cosine())

    with pytest.raises(exc_cls, match="sim failed: bad"):
        similarity("good", "bad", extractor=extractor, measure=Cosine())


@pytest.mark.parametrize("bad_input", ["bad_item", "none_return", "int_return"])
def test_non_string_and_non_iterable_features_raise_type_error_across_apis(bad_input):
    class InvalidResultExtractor:
        def apply(self, text):
            if text == "bad_item":
                return (item for item in ("ok", 123))
            if text == "none_return":
                return None
            if text == "int_return":
                return 42
            return [text]

    extractor = CustomExtractor(InvalidResultExtractor())
    db = HashDb(extractor)
    db.insert("good")
    searcher = Searcher(db, Cosine())

    with pytest.raises(TypeError):
        extractor.apply(bad_input)

    with pytest.raises(TypeError):
        db.insert(bad_input)
    assert len(db) == 1
    assert db.strings() == ["good"]

    with pytest.raises(TypeError):
        searcher.search(bad_input, 0.5)

    with pytest.raises(TypeError):
        searcher.ranked_search(bad_input, 0.5)

    with pytest.raises(TypeError):
        similarity(bad_input, "good", extractor=extractor, measure=Cosine())

    with pytest.raises(TypeError):
        similarity("good", bad_input, extractor=extractor, measure=Cosine())


def test_reentrant_db_and_searcher_access_in_custom_extractor():
    observed = []
    state: dict[str, object] = {}

    class ReentrantExtractor:
        def apply(self, text):
            db = state["db"]
            if text == "trigger_insert":
                observed.append(("len", len(db)))
                observed.append(("search", Searcher(db, Cosine()).search("seed", 1.0)))
                db.insert("nested")
                return ["outer"]
            if text == "trigger_search":
                observed.append(("search_len", len(db)))
                return ["seed"]
            return text.split()

    db = HashDb(CustomExtractor(ReentrantExtractor()))
    state["db"] = db
    db.insert("seed")
    searcher = Searcher(db, Cosine())

    db.insert("trigger_insert")
    assert db.strings() == ["seed", "nested", "trigger_insert"]
    assert searcher.search("trigger_search", 1.0) == ["seed"]
    assert observed == [("len", 1), ("search", ["seed"]), ("search_len", 3)]


def test_concurrent_custom_extractor_queries_with_interleaved_errors():
    extractor = CustomExtractor(MidIteratorFailingExtractor("bad", RuntimeError, "boom"))
    db = HashDb(extractor)
    db.insert("alpha beta")
    db.insert("gamma delta")
    searcher = Searcher(db, Cosine())

    queries = ["alpha beta", "bad", "gamma delta", "bad"] * 12

    def run_query(query):
        if query == "bad":
            with pytest.raises(RuntimeError, match="boom: bad"):
                searcher.ranked_search(query, 0.5)
            return "error"
        return searcher.ranked_search(query, 0.5)

    with ThreadPoolExecutor(max_workers=6) as pool:
        results = list(pool.map(run_query, queries))

    assert results[:4] == [
        [("alpha beta", 1.0)],
        "error",
        [("gamma delta", 1.0)],
        "error",
    ]
    assert len(db) == 2
    assert searcher.search("alpha beta", 1.0) == ["alpha beta"]
