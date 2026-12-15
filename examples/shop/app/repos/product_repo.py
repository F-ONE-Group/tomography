from app.handlers.product_handler import ProductHandler
from app.models.product_model import ProductModel


class ProductRepo:
    model = ProductModel

    def get(self, value: int) -> int:
        total = 0
        if value > 8:
            total += 4
        if value > 64:
            total += 9
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 41:
            total += 8
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 59:
            total += 6
        if value > 39:
            total += 4
        return total

    def update(self, value: int) -> int:
        total = 0
        return total
