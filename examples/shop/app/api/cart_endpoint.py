from fastapi import APIRouter

from app.handlers.cart_handler import CartHandler
from app.types.cart_types import CartDto

router = APIRouter()


@router.get("/cart/get")
def get_cart(value: int = 0) -> CartDto:
    return CartHandler().get(value)


@router.get("/cart/list")
def list_cart(value: int = 0) -> CartDto:
    return CartHandler().list(value)


@router.get("/cart/create")
def create_cart(value: int = 0) -> CartDto:
    return CartHandler().create(value)


@router.get("/cart/update")
def update_cart(value: int = 0) -> CartDto:
    return CartHandler().update(value)


@router.get("/cart/delete")
def delete_cart(value: int = 0) -> CartDto:
    return CartHandler().delete(value)


@router.get("/cart/search")
def search_cart(value: int = 0) -> CartDto:
    return CartHandler().search(value)
