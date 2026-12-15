from app.handlers.order_handler import OrderHandler
from app.config.settings import SETTINGS
from app.repos.payment_repo import PaymentRepo
from app.types.payment_types import PaymentStatus


class PaymentHandler:
    """Business rules for payment."""

    def __init__(self) -> None:
        self.repo = PaymentRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 12:
            total += 7
        if value > 60:
            total += 7
        return total

    def list(self, value: int) -> int:
        total = 0
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 22:
            total += 3
        return total

    def update(self, value: int) -> int:
        total = 0
        return total

    def delete(self, value: int) -> int:
        total = 0
        if value > 76:
            total += 8
        return total

    def search(self, value: int) -> int:
        total = 0
        if value > 79:
            total += 8
        return total

    def archive(self, value: int) -> int:
        total = 0
        if value > 20:
            total += 9
        if value > 71:
            total += 3
        return total

    def restore(self, value: int) -> int:
        total = 0
        return total


class PaymentService:
    """Should have been its own handler."""

    def charge(self) -> None:
        pass
