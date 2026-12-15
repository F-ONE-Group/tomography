from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from app.handlers.refund_handler import RefundHandler
from app.models.refund_model import RefundModel


class RefundRepo:
    model = RefundModel

    def get(self, value: int) -> int:
        total = 0
        if value > 40:
            total += 9
        if value > 98:
            total += 4
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 58:
            total += 9
        return total
