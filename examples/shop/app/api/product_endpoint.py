from fastapi import APIRouter

from app.handlers.product_handler import ProductHandler
from app.types.product_types import ProductDto

router = APIRouter()


@router.get("/product/get")
def get_product(value: int = 0) -> ProductDto:
    return ProductHandler().get(value)


@router.get("/product/list")
def list_product(value: int = 0) -> ProductDto:
    return ProductHandler().list(value)


@router.get("/product/create")
def create_product(value: int = 0) -> ProductDto:
    return ProductHandler().create(value)


@router.get("/product/update")
def update_product(value: int = 0) -> ProductDto:
    return ProductHandler().update(value)


@router.get("/product/delete")
def delete_product(value: int = 0) -> ProductDto:
    return ProductHandler().delete(value)


@router.get("/product/search")
def search_product(value: int = 0) -> ProductDto:
    return ProductHandler().search(value)


@router.get("/product/archive")
def archive_product(value: int = 0) -> ProductDto:
    return ProductHandler().archive(value)


@router.get("/product/restore")
def restore_product(value: int = 0) -> ProductDto:
    return ProductHandler().restore(value)


@router.get("/product/count")
def count_product(value: int = 0) -> ProductDto:
    return ProductHandler().count(value)
