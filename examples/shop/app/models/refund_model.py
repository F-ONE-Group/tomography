from sqlalchemy.orm import Mapped, mapped_column

from app.types.refund_types import RefundStatus


class RefundModel:
    __tablename__ = "refund"
    status: RefundStatus
    field_0: Mapped[str] = mapped_column()
    field_1: Mapped[str] = mapped_column()
    field_2: Mapped[str] = mapped_column()
    field_3: Mapped[str] = mapped_column()
    field_4: Mapped[str] = mapped_column()
    field_5: Mapped[str] = mapped_column()
