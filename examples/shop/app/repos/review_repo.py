from app.models.review_model import ReviewModel


class ReviewRepo:
    model = ReviewModel

    def get(self, value: int) -> int:
        total = 0
        if value > 87:
            total += 5
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 20:
            total += 9
        return total
