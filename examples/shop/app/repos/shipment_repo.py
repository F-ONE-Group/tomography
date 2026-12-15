from app.models.shipment_model import ShipmentModel


class ShipmentRepo:
    model = ShipmentModel

    def get(self, value: int) -> int:
        total = 0
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 24:
            total += 1
        return total


def shipment_cost(weight: int) -> int:
    return weight * 2
