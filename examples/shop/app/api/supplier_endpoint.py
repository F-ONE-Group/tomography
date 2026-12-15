from fastapi import APIRouter

from app.handlers.supplier_handler import SupplierHandler
from app.types.supplier_types import SupplierDto

router = APIRouter()


@router.get("/supplier/get")
def get_supplier(value: int = 0) -> SupplierDto:
    return SupplierHandler().get(value)


@router.get("/supplier/list")
def list_supplier(value: int = 0) -> SupplierDto:
    return SupplierHandler().list(value)
