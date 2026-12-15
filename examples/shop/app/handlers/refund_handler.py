from app.config.settings import SETTINGS
from app.repos.refund_repo import RefundRepo
from app.types.refund_types import RefundStatus


class RefundHandler:
    """Business rules for refund."""

    def __init__(self) -> None:
        self.repo = RefundRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 54:
            total += 5
        if value > 80:
            total += 3
        if value > 6:
            total += 9
        if value > 91:
            total += 4
        return total

    def list(self, value: int) -> int:
        total = 0
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 34:
            total += 1
        return total

    def update(self, value: int) -> int:
        total = 0
        if value > 26:
            total += 5
        return total
