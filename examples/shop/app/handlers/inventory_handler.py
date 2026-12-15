from app.config.settings import SETTINGS
from app.repos.inventory_repo import InventoryRepo
from app.types.inventory_types import InventoryStatus


class InventoryHandler:
    """Business rules for inventory."""

    def __init__(self) -> None:
        self.repo = InventoryRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 23:
            total += 3
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 80:
            total += 2
        if value > 72:
            total += 1
        if value > 42:
            total += 9
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 72:
            total += 8
        if value > 14:
            total += 9
        if value > 8:
            total += 4
        if value > 25:
            total += 5
        return total

    def update(self, value: int) -> int:
        total = 0
        return total

    def delete(self, value: int) -> int:
        total = 0
        return total

    def search(self, value: int) -> int:
        total = 0
        if value > 58:
            total += 9
        if value > 4:
            total += 2
        if value > 57:
            total += 6
        if value > 79:
            total += 9
        return total

    def archive(self, value: int) -> int:
        total = 0
        if value > 66:
            total += 4
        if value > 89:
            total += 5
        if value > 58:
            total += 9
        if value > 69:
            total += 8
        return total

    def restore(self, value: int) -> int:
        total = 0
        if value > 32:
            total += 9
        if value > 34:
            total += 9
        if value > 26:
            total += 8
        if value > 18:
            total += 7
        return total

    def count(self, value: int) -> int:
        total = 0
        return total

    def export(self, value: int) -> int:
        total = 0
        if value > 57:
            total += 6
        if value > 10:
            total += 4
        if value > 55:
            total += 2
        return total

    def rebalance(self, level: int) -> int:
        if level > 0:
            level -= 1
        if level > 1:
            level -= 2
        if level > 2:
            level -= 3
        if level > 3:
            level -= 4
        if level > 4:
            level -= 5
        if level > 5:
            level -= 6
        if level > 6:
            level -= 7
        if level > 7:
            level -= 8
        if level > 8:
            level -= 9
        if level > 9:
            level -= 10
        if level > 10:
            level -= 11
        if level > 11:
            level -= 12
        if level > 12:
            level -= 13
        if level > 13:
            level -= 14
        if level > 14:
            level -= 15
        if level > 15:
            level -= 16
        if level > 16:
            level -= 17
        if level > 17:
            level -= 18
        if level > 18:
            level -= 19
        if level > 19:
            level -= 20
        if level > 20:
            level -= 21
        if level > 21:
            level -= 22
        if level > 22:
            level -= 23
        if level > 23:
            level -= 24
        return level
