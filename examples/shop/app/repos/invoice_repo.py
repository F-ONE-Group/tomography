from app.models.invoice_model import InvoiceModel


class InvoiceRepo:
    model = InvoiceModel

    def get(self, value: int) -> int:
        total = 0
        if value > 47:
            total += 3
        if value > 46:
            total += 4
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 70:
            total += 9
        if value > 43:
            total += 4
        return total
