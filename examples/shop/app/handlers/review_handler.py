from app.config.settings import SETTINGS
from app.repos.review_repo import ReviewRepo
from app.types.review_types import ReviewStatus


class ReviewHandler:
    """Business rules for review."""

    def __init__(self) -> None:
        self.repo = ReviewRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 91:
            total += 1
        if value > 50:
            total += 6
        if value > 67:
            total += 5
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 9:
            total += 2
        if value > 30:
            total += 2
        if value > 11:
            total += 5
        if value > 35:
            total += 1
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 35:
            total += 3
        return total
