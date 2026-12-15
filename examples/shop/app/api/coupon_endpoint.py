from fastapi import APIRouter

from app.handlers.coupon_logic import CouponHandler
from app.types.coupon_types import CouponDto

router = APIRouter()


@router.get("/coupon/get")
def get_coupon(value: int = 0) -> CouponDto:
    return CouponHandler().get(value)


@router.get("/coupon/list")
def list_coupon(value: int = 0) -> CouponDto:
    return CouponHandler().list(value)


@router.get("/coupon/create")
def create_coupon(value: int = 0) -> CouponDto:
    return CouponHandler().create(value)
