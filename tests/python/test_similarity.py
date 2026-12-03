from concurrent.futures import ThreadPoolExecutor
import math

import pytest

from simstring_rust import similarity
from simstring_rust.database import HashDb
from simstring_rust.extractors import CharacterNgrams, CustomExtractor, WordNgrams
from simstring_rust.measures import (
    Cosine,
    Dice,
    ExactMatch,
    Jaccard,
    Overlap,
    similarity as measures_similarity,
)
from simstring_rust.searcher import Searcher


ALL_MEASURES = [Cosine, Dice, Jaccard, Overlap, ExactMatch]


class TestPairwiseSimilarity:
    def test_top_level_and_measures_exports_match(self):
        extractor = CharacterNgrams(3, "$")
        score_root = similarity(
            "first string", "second string", extractor=extractor, measure=Cosine()
        )
        score_mod = measures_similarity(
            "first string", "second string", extractor, Cosine()
        )
        assert score_root == score_mod
        assert 0.0 < score_root < 1.0

    def test_builtin_measures_character_ngrams(self):
        extractor = CharacterNgrams(2, "$")
        # "foo" -> 4 features, "fooo" -> 5 features, common = 4
        assert similarity(
            "foo", "fooo", extractor=extractor, measure=Cosine()
        ) == pytest.approx(4.0 / math.sqrt(20.0))
        assert similarity(
            "foo", "fooo", extractor=extractor, measure=Dice()
        ) == pytest.approx(8.0 / 9.0)
        assert similarity(
            "foo", "fooo", extractor=extractor, measure=Jaccard()
        ) == pytest.approx(4.0 / 5.0)
        assert similarity(
            "foo", "fooo", extractor=extractor, measure=Overlap()
        ) == pytest.approx(1.0)
        assert (
            similarity("foo", "fooo", extractor=extractor, measure=ExactMatch()) == 0.0
        )
        assert (
            similarity("foo", "foo", extractor=extractor, measure=ExactMatch()) == 1.0
        )

    def test_word_ngrams_all_measures(self):
        extractor = WordNgrams(2, " ", "_")
        # "green apples" -> 3 features, "green apples pie" -> 4 features, common = 2
        assert similarity(
            "green apples", "green apples pie", extractor=extractor, measure=Cosine()
        ) == pytest.approx(2.0 / math.sqrt(12.0))
        assert similarity(
            "green apples", "green apples pie", extractor=extractor, measure=Dice()
        ) == pytest.approx(4.0 / 7.0)
        assert similarity(
            "green apples", "green apples pie", extractor=extractor, measure=Jaccard()
        ) == pytest.approx(2.0 / 5.0)
        assert similarity(
            "green apples", "green apples pie", extractor=extractor, measure=Overlap()
        ) == pytest.approx(2.0 / 3.0)
        assert (
            similarity(
                "green apples",
                "green apples pie",
                extractor=extractor,
                measure=ExactMatch(),
            )
            == 0.0
        )
        assert (
            similarity(
                "green apples",
                "green apples",
                extractor=extractor,
                measure=ExactMatch(),
            )
            == 1.0
        )

    @pytest.mark.parametrize("measure_cls", ALL_MEASURES)
    def test_consistent_with_searcher_ranked_search(self, measure_cls):
        extractors = [
            CharacterNgrams(2, "$"),
            CharacterNgrams(3, "$"),
            WordNgrams(2, " ", "_"),
        ]
        corpus = [
            "apple",
            "apply",
            "apples",
            "banana",
            "green apples",
            "green apples pie",
            "café",
            "東京🍕",
        ]
        queries = ["apple", "green apples", "café", "東京🍕", "unknown"]

        for extractor in extractors:
            db = HashDb(extractor)
            for item in corpus:
                db.insert(item)
            searcher = Searcher(db, measure_cls())

            for query in queries:
                ranked = dict(searcher.ranked_search(query, 1e-12))
                for candidate in corpus:
                    score = similarity(
                        query, candidate, extractor=extractor, measure=measure_cls()
                    )
                    if candidate in ranked:
                        assert score == ranked[candidate]
                    else:
                        assert score == 0.0

    def test_equal_disjoint_and_unicode_strings(self):
        extractor = CharacterNgrams(3, "$")
        for text in ["first string", "café", "東京🍕", "aaaa"]:
            for measure_cls in ALL_MEASURES:
                assert similarity(
                    text, text, extractor=extractor, measure=measure_cls()
                ) == pytest.approx(1.0)

        for measure_cls in ALL_MEASURES:
            assert (
                similarity("abc", "xyz", extractor=extractor, measure=measure_cls())
                == 0.0
            )

        assert similarity("東京🍕", "東京🍜", extractor, Cosine()) == similarity(
            "東京🍜", "東京🍕", extractor, Cosine()
        )

    def test_empty_strings_and_empty_feature_sets(self):
        # Padded 2-grams still emit "$$1" for "".
        padded = CharacterNgrams(2, "$")
        for measure_cls in ALL_MEASURES:
            assert similarity("", "", extractor=padded, measure=measure_cls()) == 1.0
            assert similarity("", "abc", extractor=padded, measure=measure_cls()) == 0.0
            assert similarity("abc", "", extractor=padded, measure=measure_cls()) == 0.0

        # Unpadded 2-grams emit no features for "".
        unpadded = CharacterNgrams(2, "")
        assert similarity("", "", extractor=unpadded, measure=Cosine()) == 0.0
        assert similarity("", "", extractor=unpadded, measure=Dice()) == 1.0
        assert similarity("", "", extractor=unpadded, measure=Jaccard()) == 1.0
        assert similarity("", "", extractor=unpadded, measure=Overlap()) == 1.0
        assert similarity("", "", extractor=unpadded, measure=ExactMatch()) == 1.0

        for measure_cls in ALL_MEASURES:
            assert (
                similarity("", "ab", extractor=unpadded, measure=measure_cls()) == 0.0
            )
            assert (
                similarity("ab", "", extractor=unpadded, measure=measure_cls()) == 0.0
            )

        zero_gram = CharacterNgrams(0, "$")
        assert similarity("same", "same", extractor=zero_gram, measure=Cosine()) == 0.0
        assert (
            similarity("same", "same", extractor=zero_gram, measure=ExactMatch()) == 1.0
        )

    def test_custom_extractor_and_repeated_features(self):
        class TokenExtractor:
            def apply(self, text: str):
                yield from text.lower().split()

        extractor = CustomExtractor(TokenExtractor())
        # "foo foo bar" -> {"foo1", "foo2", "bar1"} (3)
        # "foo bar"     -> {"foo1", "bar1"} (2), common = 2
        assert similarity(
            "foo foo bar", "foo bar", extractor=extractor, measure=Cosine()
        ) == pytest.approx(2.0 / math.sqrt(6.0))
        assert similarity(
            "foo foo bar", "foo bar", extractor=extractor, measure=Jaccard()
        ) == pytest.approx(2.0 / 3.0)
        assert similarity(
            "foo foo bar", "foo bar", extractor=extractor, measure=Overlap()
        ) == pytest.approx(1.0)
        assert (
            similarity(
                "foo foo bar", "foo bar", extractor=extractor, measure=ExactMatch()
            )
            == 0.0
        )

        # Consistent with HashDb + Searcher
        db = HashDb(extractor)
        db.insert("foo bar")
        ranked = Searcher(db, Cosine()).ranked_search("foo foo bar", 0.5)
        assert ranked[0][1] == similarity(
            "foo foo bar", "foo bar", extractor=extractor, measure=Cosine()
        )

        # Empty custom extractor results follow measure conventions.
        assert similarity("", "", extractor=extractor, measure=Cosine()) == 0.0
        assert similarity("", "", extractor=extractor, measure=Dice()) == 1.0

    def test_custom_extractor_exception_propagates_cleanly(self):
        class FailingExtractor:
            def apply(self, text: str):
                raise ValueError(f"boom: {text}")

        extractor = CustomExtractor(FailingExtractor())
        with pytest.raises(ValueError, match="boom: first"):
            similarity("first", "second", extractor=extractor, measure=Cosine())

        class NonStringExtractor:
            def apply(self, text: str):
                return [123]

        bad_extractor = CustomExtractor(NonStringExtractor())
        with pytest.raises(TypeError):
            similarity("first", "second", extractor=bad_extractor, measure=Cosine())

    def test_invalid_arguments_raise_type_error(self):
        extractor = CharacterNgrams(2, "$")

        with pytest.raises(TypeError):
            similarity("a", "b")

        with pytest.raises(TypeError):
            similarity("a", "b", extractor=extractor)

        with pytest.raises(
            TypeError,
            match="Extractor must be CharacterNgrams, WordNgrams, or CustomExtractor",
        ):
            similarity("a", "b", extractor="not an extractor", measure=Cosine())

        with pytest.raises(
            TypeError,
            match="Measure must be one of Cosine, Dice, Jaccard, Overlap, ExactMatch",
        ):
            similarity("a", "b", extractor=extractor, measure="not a measure")

    def test_concurrent_pairwise_similarity(self):
        extractor = CharacterNgrams(3, "$")
        pairs = [
            ("first string", "second string"),
            ("apple", "apply"),
            ("café", "cafe"),
        ] * 50
        expected = [
            similarity(a, b, extractor=extractor, measure=Cosine()) for a, b in pairs
        ]
        with ThreadPoolExecutor(max_workers=8) as pool:
            actual = list(
                pool.map(
                    lambda pair: similarity(
                        pair[0], pair[1], extractor=extractor, measure=Cosine()
                    ),
                    pairs,
                )
            )
        assert actual == expected
