from sqlalchemy.orm import Mapped, mapped_column

from app.types.inventory_types import InventoryStatus


class InventoryModel:
    __tablename__ = "inventory"
    status: InventoryStatus
    field_0: Mapped[str] = mapped_column()
    field_1: Mapped[str] = mapped_column()
    field_2: Mapped[str] = mapped_column()
    field_3: Mapped[str] = mapped_column()
    field_4: Mapped[str] = mapped_column()
    field_5: Mapped[str] = mapped_column()
    field_6: Mapped[str] = mapped_column()
    field_7: Mapped[str] = mapped_column()
    field_8: Mapped[str] = mapped_column()
    field_9: Mapped[str] = mapped_column()
    field_10: Mapped[str] = mapped_column()
    field_11: Mapped[str] = mapped_column()
