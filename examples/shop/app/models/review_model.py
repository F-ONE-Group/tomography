from sqlalchemy.orm import Mapped, mapped_column

from app.types.review_types import ReviewStatus


class ReviewModel:
    __tablename__ = "review"
    status: ReviewStatus
    field_0: Mapped[str] = mapped_column()
    field_1: Mapped[str] = mapped_column()
    field_2: Mapped[str] = mapped_column()
    field_3: Mapped[str] = mapped_column()
    field_4: Mapped[str] = mapped_column()
