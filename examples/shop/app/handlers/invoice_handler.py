from app.legacy.report_utils import monthly_report
from app.config.settings import SETTINGS
from app.repos.invoice_repo import InvoiceRepo
from app.types.invoice_types import InvoiceStatus


class InvoiceHandler:
    """Business rules for invoice."""

    def __init__(self) -> None:
        self.repo = InvoiceRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 60:
            total += 8
        if value > 62:
            total += 5
        if value > 11:
            total += 3
        return total

    def list(self, value: int) -> int:
        total = 0
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 95:
            total += 5
        if value > 62:
            total += 3
        return total

    def update(self, value: int) -> int:
        total = 0
        if value > 3:
            total += 4
        if value > 68:
            total += 6
        if value > 19:
            total += 9
        if value > 4:
            total += 9
        return total

    def delete(self, value: int) -> int:
        total = 0
        if value > 83:
            total += 2
        if value > 90:
            total += 5
        return total
