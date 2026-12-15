from app.handlers.customer_handler import CustomerHandler
from sqlalchemy.orm import Mapped, mapped_column

from app.types.customer_types import CustomerStatus


class CustomerModel:
    __tablename__ = "customer"
    status: CustomerStatus
    field_0: Mapped[str] = mapped_column()
    field_1: Mapped[str] = mapped_column()
    field_2: Mapped[str] = mapped_column()
    field_3: Mapped[str] = mapped_column()
    field_4: Mapped[str] = mapped_column()
    field_5: Mapped[str] = mapped_column()
    field_6: Mapped[str] = mapped_column()
    field_7: Mapped[str] = mapped_column()
    field_8: Mapped[str] = mapped_column()
