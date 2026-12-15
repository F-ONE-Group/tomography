from fastapi import APIRouter

from app.handlers.refund_handler import RefundHandler
from app.types.refund_types import RefundDto

router = APIRouter()


@router.get("/refund/get")
def get_refund(value: int = 0) -> RefundDto:
    return RefundHandler().get(value)


@router.get("/refund/list")
def list_refund(value: int = 0) -> RefundDto:
    return RefundHandler().list(value)


@router.get("/refund/create")
def create_refund(value: int = 0) -> RefundDto:
    return RefundHandler().create(value)


@router.get("/refund/update")
def update_refund(value: int = 0) -> RefundDto:
    return RefundHandler().update(value)
