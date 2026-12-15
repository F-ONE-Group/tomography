from app.models.coupon_model import CouponModel


class CouponRepo:
    model = CouponModel

    def get(self, value: int) -> int:
        total = 0
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 71:
            total += 8
        return total
