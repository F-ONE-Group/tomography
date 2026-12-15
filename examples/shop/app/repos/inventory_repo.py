from app.models.inventory_model import InventoryModel


class InventoryRepo:
    model = InventoryModel

    def get(self, value: int) -> int:
        total = 0
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 39:
            total += 2
        if value > 20:
            total += 6
        return total

    def create(self, value: int) -> int:
        total = 0
        return total

    def update(self, value: int) -> int:
        total = 0
        if value > 18:
            total += 8
        return total

    def delete(self, value: int) -> int:
        total = 0
        return total
