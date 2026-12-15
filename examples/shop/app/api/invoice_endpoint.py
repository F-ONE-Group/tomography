from fastapi import APIRouter

from app.handlers.invoice_handler import InvoiceHandler
from app.types.invoice_types import InvoiceDto

router = APIRouter()


@router.get("/invoice/get")
def get_invoice(value: int = 0) -> InvoiceDto:
    return InvoiceHandler().get(value)


@router.get("/invoice/list")
def list_invoice(value: int = 0) -> InvoiceDto:
    return InvoiceHandler().list(value)


@router.get("/invoice/create")
def create_invoice(value: int = 0) -> InvoiceDto:
    return InvoiceHandler().create(value)


@router.get("/invoice/update")
def update_invoice(value: int = 0) -> InvoiceDto:
    return InvoiceHandler().update(value)


@router.get("/invoice/delete")
def delete_invoice(value: int = 0) -> InvoiceDto:
    return InvoiceHandler().delete(value)
