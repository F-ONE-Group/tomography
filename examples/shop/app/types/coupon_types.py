from dataclasses import dataclass
from enum import Enum


class CouponStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class CouponDto:
    field_0: str
    field_1: str
    field_2: str
