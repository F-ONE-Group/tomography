from app.config.settings import SETTINGS
from app.repos.shipment_repo import ShipmentRepo
from app.types.shipment_types import ShipmentStatus


class ShipmentHandler:
    """Business rules for shipment."""

    def __init__(self) -> None:
        self.repo = ShipmentRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 28:
            total += 5
        if value > 65:
            total += 4
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 42:
            total += 5
        if value > 70:
            total += 7
        if value > 17:
            total += 1
        if value > 95:
            total += 6
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 85:
            total += 9
        if value > 54:
            total += 9
        if value > 17:
            total += 9
        return total

    def update(self, value: int) -> int:
        total = 0
        if value > 68:
            total += 9
        return total
