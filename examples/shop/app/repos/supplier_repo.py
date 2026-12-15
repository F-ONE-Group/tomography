from app.models.supplier_model import SupplierModel


class SupplierRepo:
    model = SupplierModel

    def get(self, value: int) -> int:
        total = 0
        if value > 29:
            total += 2
        if value > 34:
            total += 2
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 2:
            total += 6
        return total
