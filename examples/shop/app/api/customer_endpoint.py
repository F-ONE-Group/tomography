from fastapi import APIRouter

from app.handlers.customer_handler import CustomerHandler
from app.types.customer_types import CustomerDto

router = APIRouter()


@router.get("/customer/get")
def get_customer(value: int = 0) -> CustomerDto:
    return CustomerHandler().get(value)


@router.get("/customer/list")
def list_customer(value: int = 0) -> CustomerDto:
    return CustomerHandler().list(value)


@router.get("/customer/create")
def create_customer(value: int = 0) -> CustomerDto:
    return CustomerHandler().create(value)


@router.get("/customer/update")
def update_customer(value: int = 0) -> CustomerDto:
    return CustomerHandler().update(value)


@router.get("/customer/delete")
def delete_customer(value: int = 0) -> CustomerDto:
    return CustomerHandler().delete(value)


@router.get("/customer/search")
def search_customer(value: int = 0) -> CustomerDto:
    return CustomerHandler().search(value)


@router.get("/customer/archive")
def archive_customer(value: int = 0) -> CustomerDto:
    return CustomerHandler().archive(value)
