from dataclasses import dataclass
from enum import Enum


class RefundStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class RefundDto:
    field_0: str
    field_1: str
    field_2: str
    field_3: str
