from app.config.settings import SETTINGS
from app.repos.product_repo import ProductRepo
from app.types.product_types import ProductStatus


class ProductHandler:
    """Business rules for product."""

    def __init__(self) -> None:
        self.repo = ProductRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 20:
            total += 7
        if value > 84:
            total += 1
        return total

    def list(self, value: int) -> int:
        total = 0
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 13:
            total += 6
        if value > 75:
            total += 1
        if value > 65:
            total += 4
        if value > 5:
            total += 2
        return total

    def update(self, value: int) -> int:
        total = 0
        if value > 54:
            total += 2
        if value > 31:
            total += 2
        if value > 71:
            total += 7
        return total

    def delete(self, value: int) -> int:
        total = 0
        return total

    def search(self, value: int) -> int:
        total = 0
        if value > 16:
            total += 4
        if value > 81:
            total += 1
        if value > 74:
            total += 7
        if value > 7:
            total += 4
        return total

    def archive(self, value: int) -> int:
        total = 0
        return total

    def restore(self, value: int) -> int:
        total = 0
        if value > 18:
            total += 5
        if value > 54:
            total += 3
        if value > 70:
            total += 2
        if value > 74:
            total += 5
        return total

    def count(self, value: int) -> int:
        total = 0
        if value > 88:
            total += 3
        if value > 14:
            total += 4
        if value > 48:
            total += 2
        if value > 71:
            total += 2
        return total
