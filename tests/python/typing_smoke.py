"""Static typing smoke test for the simstring_rust public Python API.

Validated with ``mypy --strict tests/python/typing_smoke.py`` against the
installed wheel so both positive return types and negative argument checks
are exercised.
"""

from collections.abc import Iterable, Iterator
from pathlib import Path
from typing import TYPE_CHECKING

import simstring_rust
from simstring_rust import similarity
from simstring_rust.database import HashDb
from simstring_rust.errors import SearchError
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


class _ListExtractor:
    def apply(self, text: str) -> list[str]:
        return list(text)


class _GeneratorExtractor:
    def apply(self, value: str) -> Iterator[str]:
        yield from value.split()


class _IterableExtractor:
    def apply(self, text: str) -> Iterable[str]:
        return tuple(text.split())


def check_public_api(directory: Path) -> None:
    char_extractor: CharacterNgrams = CharacterNgrams(2, "$")
    char_extractor_kw: CharacterNgrams = CharacterNgrams(n=3, endmarker="$")
    word_extractor: WordNgrams = WordNgrams(2, " ", "_")
    word_extractor_kw: WordNgrams = WordNgrams(n=2, splitter=" ", padder="_")
    custom_list: CustomExtractor = CustomExtractor(_ListExtractor())
    custom_gen: CustomExtractor = CustomExtractor(_GeneratorExtractor())
    custom_iter: CustomExtractor = CustomExtractor(_IterableExtractor())

    char_features: list[str] = char_extractor.apply("apple")
    char_features_kw: list[str] = char_extractor_kw.apply("apple")
    word_features: list[str] = word_extractor.apply("green apples")
    word_features_kw: list[str] = word_extractor_kw.apply("green apples")
    custom_features: list[str] = custom_list.apply("apple")
    custom_gen_features: list[str] = custom_gen.apply("green apples")
    custom_iter_features: list[str] = custom_iter.apply("green apples")
    _ = (
        char_features,
        char_features_kw,
        word_features,
        word_features_kw,
        custom_features,
        custom_gen_features,
        custom_iter_features,
    )

    cosine: Cosine = Cosine()
    dice: Dice = Dice()
    exact: ExactMatch = ExactMatch()
    jaccard: Jaccard = Jaccard()
    overlap: Overlap = Overlap()

    score_root: float = similarity("apple", "apply", char_extractor, cosine)
    score_root_kw: float = simstring_rust.similarity(
        "apple", "apply", extractor=word_extractor, measure=dice
    )
    score_mod: float = measures_similarity(
        "apple", "apply", custom_list, jaccard
    )
    score_overlap: float = similarity("apple", "apply", char_extractor, overlap)
    score_exact: float = similarity("apple", "apply", char_extractor, exact)
    _ = (score_root, score_root_kw, score_mod, score_overlap, score_exact)

    db: HashDb = HashDb(char_extractor)
    db_word: HashDb = HashDb(word_extractor)
    db_custom: HashDb = HashDb(custom_list)
    db.insert("apple")
    db.insert("apply")
    size: int = len(db)
    stored: list[str] = db.strings()
    db.save_to_file(directory, "snapshot.ssdb")
    db.save_to_file(str(directory), Path("snapshot.ssdb"))
    restored: HashDb = HashDb.load_from_file(directory, "snapshot.ssdb")
    restored_str: HashDb = HashDb.load_from_file(str(directory), Path("snapshot.ssdb"))
    db.clear()
    _ = (db_word, db_custom, size, stored, restored, restored_str)

    searcher: Searcher = Searcher(db, cosine)
    _ = Searcher(db, dice)
    _ = Searcher(db, exact)
    _ = Searcher(db, jaccard)
    _ = Searcher(db, overlap)

    matches: list[str] = searcher.search("apple", 0.8)
    ranked: list[tuple[str, float]] = searcher.ranked_search("apple", 0.8)
    _ = (matches, ranked)

    try:
        searcher.search("apple", 0.0)
    except SearchError as err:
        as_value_error: ValueError = err
        _ = as_value_error

    # Submodule access via root package import
    _ = simstring_rust.database.HashDb(simstring_rust.extractors.CharacterNgrams(2, "$"))
    _ = simstring_rust.searcher.Searcher(db, simstring_rust.measures.Cosine())
    _ = simstring_rust.errors.SearchError


if TYPE_CHECKING:
    class _MissingApply:
        pass

    _valid_extractor = CharacterNgrams(2, "$")
    _valid_db = HashDb(_valid_extractor)
    _valid_searcher = Searcher(_valid_db, Cosine())

    # Negative checks: verified by mypy --strict (--warn-unused-ignores).
    HashDb("not an extractor")  # type: ignore[arg-type]
    Searcher(_valid_db, "not a measure")  # type: ignore[arg-type]
    similarity("a", "b", "not an extractor", Cosine())  # type: ignore[arg-type]
    similarity("a", "b", _valid_extractor, "not a measure")  # type: ignore[arg-type]
    CustomExtractor(_MissingApply())  # type: ignore[arg-type]
    _valid_searcher.search("apple", "0.8")  # type: ignore[arg-type]
