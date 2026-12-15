from dataclasses import dataclass
from enum import Enum


class CartStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class CartDto:
    field_0: str
    field_1: str
    field_2: str
    field_3: str
    field_4: str
    field_5: str
