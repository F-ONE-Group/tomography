from sqlalchemy import select

from app.repos.order_repo import OrderRepo
from fastapi import APIRouter

from app.handlers.order_handler import OrderHandler
from app.types.order_types import OrderDto

router = APIRouter()


@router.get("/order/get")
def get_order(value: int = 0) -> OrderDto:
    return OrderHandler().get(value)


@router.get("/order/list")
def list_order(value: int = 0) -> OrderDto:
    return OrderHandler().list(value)


@router.get("/order/create")
def create_order(value: int = 0) -> OrderDto:
    return OrderHandler().create(value)


@router.get("/order/update")
def update_order(value: int = 0) -> OrderDto:
    return OrderHandler().update(value)


@router.get("/order/delete")
def delete_order(value: int = 0) -> OrderDto:
    return OrderHandler().delete(value)


@router.get("/order/search")
def search_order(value: int = 0) -> OrderDto:
    return OrderHandler().search(value)


@router.get("/order/archive")
def archive_order(value: int = 0) -> OrderDto:
    return OrderHandler().archive(value)


@router.get("/order/restore")
def restore_order(value: int = 0) -> OrderDto:
    return OrderHandler().restore(value)


@router.get("/order/count")
def count_order(value: int = 0) -> OrderDto:
    return OrderHandler().count(value)


@router.get("/order/export")
def export_order(value: int = 0) -> OrderDto:
    return OrderHandler().export(value)


@router.get("/order/merge")
def merge_order(value: int = 0) -> OrderDto:
    return OrderHandler().merge(value)


@router.get("/order/split")
def split_order(value: int = 0) -> OrderDto:
    return OrderHandler().split(value)


@router.get("/order/validate")
def validate_order(value: int = 0) -> OrderDto:
    return OrderHandler().validate(value)


@router.get("/order/summarize")
def summarize_order(value: int = 0) -> OrderDto:
    return OrderHandler().summarize(value)
