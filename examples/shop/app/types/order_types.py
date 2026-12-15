from dataclasses import dataclass
from enum import Enum


class OrderStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class OrderDto:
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
    field_10: str
    field_11: str
    field_12: str
    field_13: str
