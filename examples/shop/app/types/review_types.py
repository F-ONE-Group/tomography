from dataclasses import dataclass
from enum import Enum


class ReviewStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class ReviewDto:
    field_0: str
    field_1: str
    field_2: str
