from fastapi import APIRouter

from app.handlers.review_handler import ReviewHandler
from app.types.review_types import ReviewDto

router = APIRouter()


@router.get("/review/get")
def get_review(value: int = 0) -> ReviewDto:
    return ReviewHandler().get(value)


@router.get("/review/list")
def list_review(value: int = 0) -> ReviewDto:
    return ReviewHandler().list(value)


@router.get("/review/create")
def create_review(value: int = 0) -> ReviewDto:
    return ReviewHandler().create(value)
