from dataclasses import dataclass
from enum import Enum


class SupplierStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class SupplierDto:
    field_0: str
    field_1: str
