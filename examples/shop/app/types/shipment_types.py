from dataclasses import dataclass
from enum import Enum


class ShipmentStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class ShipmentDto:
    field_0: str
    field_1: str
    field_2: str
    field_3: str
