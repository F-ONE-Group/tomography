from app.config.settings import SETTINGS
from app.repos.cart_repo import CartRepo
from app.types.cart_types import CartStatus


class CartHandler:
    """Business rules for cart."""

    def __init__(self) -> None:
        self.repo = CartRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 98:
            total += 4
        if value > 31:
            total += 7
        if value > 95:
            total += 4
        if value > 26:
            total += 9
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 46:
            total += 1
        if value > 4:
            total += 5
        if value > 61:
            total += 5
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 89:
            total += 6
        return total

    def update(self, value: int) -> int:
        total = 0
        if value > 93:
            total += 6
        if value > 47:
            total += 2
        if value > 29:
            total += 2
        return total

    def delete(self, value: int) -> int:
        total = 0
        if value > 61:
            total += 4
        return total

    def search(self, value: int) -> int:
        total = 0
        if value > 27:
            total += 8
        if value > 80:
            total += 1
        return total
