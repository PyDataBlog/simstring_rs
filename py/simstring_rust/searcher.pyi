from typing import final

from .database import HashDb
from .measures import Cosine, Dice, ExactMatch, Jaccard, Overlap

__all__ = ["Searcher"]

@final
class Searcher:
    def __new__(
        cls,
        db: HashDb,
        measure: Cosine | Dice | ExactMatch | Jaccard | Overlap,
    ) -> Searcher: ...
    def search(self, query_string: str, alpha: float) -> list[str]: ...
    def ranked_search(self, query_string: str, alpha: float) -> list[tuple[str, float]]: ...
