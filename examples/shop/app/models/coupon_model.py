from sqlalchemy.orm import Mapped, mapped_column

from app.types.coupon_types import CouponStatus


class CouponModel:
    __tablename__ = "coupon"
    status: CouponStatus
    field_0: Mapped[str] = mapped_column()
    field_1: Mapped[str] = mapped_column()
    field_2: Mapped[str] = mapped_column()
    field_3: Mapped[str] = mapped_column()
    field_4: Mapped[str] = mapped_column()
