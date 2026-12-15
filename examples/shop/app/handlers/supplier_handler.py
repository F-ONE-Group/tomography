from app.config.settings import SETTINGS
from app.repos.supplier_repo import SupplierRepo
from app.types.supplier_types import SupplierStatus


class SupplierHandler:
    """Business rules for supplier."""

    def __init__(self) -> None:
        self.repo = SupplierRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 74:
            total += 8
        if value > 90:
            total += 6
        if value > 12:
            total += 5
        if value > 8:
            total += 3
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 10:
            total += 5
        if value > 3:
            total += 2
        if value > 34:
            total += 2
        return total
