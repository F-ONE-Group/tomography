from app.models.invoice_model import InvoiceModel
from dataclasses import dataclass
from enum import Enum


class InvoiceStatus(Enum):
    ACTIVE = "active"
    CLOSED = "closed"


@dataclass
class InvoiceDto:
    field_0: str
    field_1: str
    field_2: str
    field_3: str
    field_4: str
