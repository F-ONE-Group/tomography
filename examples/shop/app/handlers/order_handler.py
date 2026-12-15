from app.handlers.payment_handler import PaymentHandler
from app.config.settings import SETTINGS
from app.repos.order_repo import OrderRepo
from app.types.order_types import OrderStatus


class OrderHandler:
    """Business rules for order."""

    def __init__(self) -> None:
        self.repo = OrderRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 11:
            total += 5
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 64:
            total += 6
        if value > 94:
            total += 8
        if value > 37:
            total += 2
        if value > 16:
            total += 9
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 22:
            total += 6
        if value > 20:
            total += 8
        if value > 54:
            total += 1
        return total

    def update(self, value: int) -> int:
        total = 0
        return total

    def delete(self, value: int) -> int:
        total = 0
        if value > 74:
            total += 6
        if value > 44:
            total += 6
        if value > 77:
            total += 8
        if value > 75:
            total += 8
        return total

    def search(self, value: int) -> int:
        total = 0
        return total

    def archive(self, value: int) -> int:
        total = 0
        return total

    def restore(self, value: int) -> int:
        total = 0
        if value > 61:
            total += 2
        if value > 8:
            total += 5
        return total

    def count(self, value: int) -> int:
        total = 0
        if value > 88:
            total += 8
        if value > 37:
            total += 7
        if value > 86:
            total += 6
        if value > 3:
            total += 8
        return total

    def export(self, value: int) -> int:
        total = 0
        if value > 22:
            total += 2
        if value > 64:
            total += 1
        return total

    def merge(self, value: int) -> int:
        total = 0
        if value > 99:
            total += 5
        return total

    def split(self, value: int) -> int:
        total = 0
        if value > 95:
            total += 4
        return total

    def validate(self, value: int) -> int:
        total = 0
        if value > 51:
            total += 8
        if value > 11:
            total += 3
        if value > 58:
            total += 7
        return total

    def summarize(self, value: int) -> int:
        total = 0
        if value > 36:
            total += 3
        if value > 56:
            total += 9
        if value > 36:
            total += 7
        if value > 46:
            total += 7
        return total
