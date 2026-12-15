from app.config.settings import SETTINGS
from app.repos.coupon_repo import CouponRepo
from app.types.coupon_types import CouponStatus


class CouponHandler:
    """Business rules for coupon."""

    def __init__(self) -> None:
        self.repo = CouponRepo()

    def get(self, value: int) -> int:
        total = 0
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 63:
            total += 3
        if value > 86:
            total += 4
        if value > 21:
            total += 7
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 52:
            total += 6
        if value > 54:
            total += 4
        if value > 46:
            total += 6
        if value > 12:
            total += 6
        return total
