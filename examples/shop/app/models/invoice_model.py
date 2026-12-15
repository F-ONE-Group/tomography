from sqlalchemy.orm import Mapped, mapped_column

from app.types.invoice_types import InvoiceStatus


class InvoiceModel:
    __tablename__ = "invoice"
    status: InvoiceStatus
    field_0: Mapped[str] = mapped_column()
    field_1: Mapped[str] = mapped_column()
    field_2: Mapped[str] = mapped_column()
    field_3: Mapped[str] = mapped_column()
    field_4: Mapped[str] = mapped_column()
    field_5: Mapped[str] = mapped_column()
    field_6: Mapped[str] = mapped_column()
