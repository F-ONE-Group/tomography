from fastapi import APIRouter

from app.handlers.shipment_handler import ShipmentHandler
from app.types.shipment_types import ShipmentDto

router = APIRouter()


@router.get("/shipment/get")
def get_shipment(value: int = 0) -> ShipmentDto:
    return ShipmentHandler().get(value)


@router.get("/shipment/list")
def list_shipment(value: int = 0) -> ShipmentDto:
    return ShipmentHandler().list(value)


@router.get("/shipment/create")
def create_shipment(value: int = 0) -> ShipmentDto:
    return ShipmentHandler().create(value)


@router.get("/shipment/update")
def update_shipment(value: int = 0) -> ShipmentDto:
    return ShipmentHandler().update(value)
