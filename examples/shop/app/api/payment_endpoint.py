from fastapi import APIRouter

from app.handlers.payment_handler import PaymentHandler
from app.types.payment_types import PaymentDto

router = APIRouter()


@router.get("/payment/get")
def get_payment(value: int = 0) -> PaymentDto:
    return PaymentHandler().get(value)


@router.get("/payment/list")
def list_payment(value: int = 0) -> PaymentDto:
    return PaymentHandler().list(value)


@router.get("/payment/create")
def create_payment(value: int = 0) -> PaymentDto:
    return PaymentHandler().create(value)


@router.get("/payment/update")
def update_payment(value: int = 0) -> PaymentDto:
    return PaymentHandler().update(value)


@router.get("/payment/delete")
def delete_payment(value: int = 0) -> PaymentDto:
    return PaymentHandler().delete(value)


@router.get("/payment/search")
def search_payment(value: int = 0) -> PaymentDto:
    return PaymentHandler().search(value)


@router.get("/payment/archive")
def archive_payment(value: int = 0) -> PaymentDto:
    return PaymentHandler().archive(value)


@router.get("/payment/restore")
def restore_payment(value: int = 0) -> PaymentDto:
    return PaymentHandler().restore(value)
