from sqlalchemy.orm import Mapped, mapped_column

from app.types.supplier_types import SupplierStatus


class SupplierModel:
    __tablename__ = "supplier"
    status: SupplierStatus
    field_0: Mapped[str] = mapped_column()
    field_1: Mapped[str] = mapped_column()
    field_2: Mapped[str] = mapped_column()
    field_3: Mapped[str] = mapped_column()
