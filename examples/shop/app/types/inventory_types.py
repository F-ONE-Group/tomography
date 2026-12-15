from dataclasses import dataclass
from enum import Enum


class InventoryStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class InventoryDto:
    field_0: str
    field_1: str
    field_2: str
    field_3: str
    field_4: str
    field_5: str
    field_6: str
    field_7: str
    field_8: str
    field_9: str
