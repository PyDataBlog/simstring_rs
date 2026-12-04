from typing import final

from .extractors import CharacterNgrams, CustomExtractor, WordNgrams

__all__ = [
    "Cosine",
    "Dice",
    "ExactMatch",
    "Jaccard",
    "Overlap",
    "similarity",
]

@final
class Cosine:
    def __new__(cls) -> Cosine: ...

@final
class Dice:
    def __new__(cls) -> Dice: ...

@final
class ExactMatch:
    def __new__(cls) -> ExactMatch: ...

@final
class Jaccard:
    def __new__(cls) -> Jaccard: ...

@final
class Overlap:
    def __new__(cls) -> Overlap: ...

def similarity(
    first: str,
    second: str,
    extractor: CharacterNgrams | WordNgrams | CustomExtractor,
    measure: Cosine | Dice | ExactMatch | Jaccard | Overlap,
) -> float: ...
