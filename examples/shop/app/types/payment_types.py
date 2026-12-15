from dataclasses import dataclass
from enum import Enum


class PaymentStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class PaymentDto:
    field_0: str
    field_1: str
    field_2: str
    field_3: str
    field_4: str
    field_5: str
    field_6: str
    field_7: str
