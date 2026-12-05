"""Static typing smoke test for the simstring_rust public Python API.

Validated with ``mypy --strict tests/python/typing_smoke.py`` against the
installed wheel so both positive return types and negative argument checks
are exercised.
"""

from collections.abc import Iterator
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


def check_public_api(directory: Path) -> None:
    char_extractor: CharacterNgrams = CharacterNgrams(2, "$")
    CharacterNgrams(n=3, endmarker="$")
    word_extractor: WordNgrams = WordNgrams(2, " ", "_")
    WordNgrams(n=2, splitter=" ", padder="_")
    custom_list: CustomExtractor = CustomExtractor(_ListExtractor())
    CustomExtractor(_GeneratorExtractor())

    char_features: list[str] = char_extractor.apply("apple")
    word_features: list[str] = word_extractor.apply("green apples")
    custom_features: list[str] = custom_list.apply("apple")

    cosine: Cosine = Cosine()
    dice: Dice = Dice()
    exact: ExactMatch = ExactMatch()
    jaccard: Jaccard = Jaccard()
    overlap: Overlap = Overlap()

    score: float = similarity("apple", "apply", char_extractor, cosine)
    simstring_rust.similarity("apple", "apply", extractor=word_extractor, measure=dice)
    measures_similarity("apple", "apply", custom_list, jaccard)
    similarity("apple", "apply", char_extractor, overlap)
    similarity("apple", "apply", char_extractor, exact)

    db: HashDb = HashDb(char_extractor)
    HashDb(word_extractor)
    HashDb(custom_list)
    db.insert("apple")
    size: int = len(db)
    stored: list[str] = db.strings()
    db.save_to_file(directory, "snapshot.ssdb")
    db.save_to_file(str(directory), Path("snapshot.ssdb"))
    restored: HashDb = HashDb.load_from_file(directory, "snapshot.ssdb")
    HashDb.load_from_file(str(directory), Path("snapshot.ssdb"))
    db.clear()

    searcher: Searcher = Searcher(db, cosine)
    Searcher(db, dice)
    Searcher(db, exact)
    Searcher(db, jaccard)
    Searcher(db, overlap)

    matches: list[str] = searcher.search("apple", 0.8)
    ranked: list[tuple[str, float]] = searcher.ranked_search("apple", 0.8)

    try:
        searcher.search("apple", 0.0)
    except SearchError as err:
        _as_value_error: ValueError = err

    # Submodule access via root package import
    simstring_rust.database.HashDb(simstring_rust.extractors.CharacterNgrams(2, "$"))
    simstring_rust.searcher.Searcher(restored, simstring_rust.measures.Cosine())
    _err_cls: type[ValueError] = simstring_rust.errors.SearchError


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
