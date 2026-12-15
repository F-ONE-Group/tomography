from fastapi import APIRouter

from app.handlers.inventory_handler import InventoryHandler
from app.types.inventory_types import InventoryDto

router = APIRouter()


@router.get("/inventory/get")
def get_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().get(value)


@router.get("/inventory/list")
def list_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().list(value)


@router.get("/inventory/create")
def create_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().create(value)


@router.get("/inventory/update")
def update_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().update(value)


@router.get("/inventory/delete")
def delete_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().delete(value)


@router.get("/inventory/search")
def search_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().search(value)


@router.get("/inventory/archive")
def archive_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().archive(value)


@router.get("/inventory/restore")
def restore_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().restore(value)


@router.get("/inventory/count")
def count_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().count(value)


@router.get("/inventory/export")
def export_inventory(value: int = 0) -> InventoryDto:
    return InventoryHandler().export(value)
