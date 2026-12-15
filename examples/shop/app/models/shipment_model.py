from sqlalchemy.orm import Mapped, mapped_column

from app.types.shipment_types import ShipmentStatus


class ShipmentModel:
    __tablename__ = "shipment"
    status: ShipmentStatus
    field_0: Mapped[str] = mapped_column()
    field_1: Mapped[str] = mapped_column()
    field_2: Mapped[str] = mapped_column()
    field_3: Mapped[str] = mapped_column()
    field_4: Mapped[str] = mapped_column()
    field_5: Mapped[str] = mapped_column()
