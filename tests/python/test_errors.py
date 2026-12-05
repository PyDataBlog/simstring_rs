import pytest

from simstring_rust import similarity
from simstring_rust.database import HashDb
from simstring_rust.errors import SearchError
from simstring_rust.extractors import CustomExtractor
from simstring_rust.measures import Cosine
from simstring_rust.searcher import Searcher


class CallbackFailingExtractor:
    def __init__(self, fail_on, exc_cls=ValueError, message="callback failed"):
        self.fail_on = fail_on
        self.exc_cls = exc_cls
        self.message = message

    def apply(self, text):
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
            yield "ok_prefix"
            if text == self.fail_on:
                raise self.exc_cls(f"{self.message}: {text}")
            yield from text.split()

        return gen()


FAILING_CASES = [
    (CallbackFailingExtractor, ValueError),
    (CallbackFailingExtractor, RuntimeError),
    (MidIteratorFailingExtractor, ValueError),
    (MidIteratorFailingExtractor, RuntimeError),
]


def test_custom_extractor_missing_apply():
    class BadExtractor:
        pass

    with pytest.raises(TypeError, match="Custom extractor must provide an apply"):
        CustomExtractor(BadExtractor())


def test_custom_extractor_apply_propagates_exceptions():
    cb_ext = CustomExtractor(CallbackFailingExtractor("bad", ValueError, "boom"))
    with pytest.raises(ValueError, match="boom: bad"):
        cb_ext.apply("bad")

    iter_ext = CustomExtractor(MidIteratorFailingExtractor("bad", RuntimeError, "mid"))
    with pytest.raises(RuntimeError, match="mid: bad"):
        iter_ext.apply("bad")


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
    expected = ["alpha beta"] if extractor_cls is MidIteratorFailingExtractor else []
    assert searcher.search("ok_prefix", 0.1) == expected

    # Subsequent valid inserts still work normally.
    db.insert("gamma delta")
    assert len(db) == 2
    assert db.strings() == ["alpha beta", "gamma delta"]
    assert searcher.search("gamma delta", 1.0) == ["gamma delta"]


def test_insert_mid_iterator_failure_on_empty_db_leaves_db_empty():
    extractor = CustomExtractor(
        MidIteratorFailingExtractor("bad", ValueError, "empty db fail")
    )
    db = HashDb(extractor)
    searcher = Searcher(db, Cosine())

    with pytest.raises(ValueError, match="empty db fail: bad"):
        db.insert("bad")

    assert len(db) == 0
    assert db.strings() == []
    assert searcher.search("ok_prefix", 0.1) == []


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


def test_invalid_threshold_takes_precedence_over_failing_custom_extractor():
    extractor = CustomExtractor(CallbackFailingExtractor("bad", ValueError, "boom"))
    db = HashDb(extractor)
    searcher = Searcher(db, Cosine())

    with pytest.raises(SearchError, match=r"Invalid threshold: 0(\.0)?"):
        searcher.search("bad", 0.0)

    with pytest.raises(SearchError, match=r"Invalid threshold: 1\.5"):
        searcher.ranked_search("bad", 1.5)


@pytest.mark.parametrize(("extractor_cls", "exc_cls"), FAILING_CASES)
def test_similarity_propagates_exceptions_for_both_arguments(extractor_cls, exc_cls):
    extractor = CustomExtractor(extractor_cls("bad", exc_cls, "sim failed"))

    with pytest.raises(exc_cls, match="sim failed: bad"):
        similarity("bad", "good", extractor=extractor, measure=Cosine())

    with pytest.raises(exc_cls, match="sim failed: bad"):
        similarity("good", "bad", extractor=extractor, measure=Cosine())


def test_non_string_feature_raises_type_error_across_apis():
    class NonStringOnBad:
        def apply(self, text):
            if text == "bad":
                yield "ok"
                yield 123
            else:
                yield text

    extractor = CustomExtractor(NonStringOnBad())
    db = HashDb(extractor)
    db.insert("good")
    searcher = Searcher(db, Cosine())

    with pytest.raises(TypeError):
        db.insert("bad")
    assert len(db) == 1
    assert db.strings() == ["good"]

    with pytest.raises(TypeError):
        searcher.search("bad", 0.5)

    with pytest.raises(TypeError):
        searcher.ranked_search("bad", 0.5)

    with pytest.raises(TypeError):
        similarity("bad", "good", extractor=extractor, measure=Cosine())

    with pytest.raises(TypeError):
        similarity("good", "bad", extractor=extractor, measure=Cosine())
