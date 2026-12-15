from app.models.order_model import OrderModel


class OrderRepo:
    model = OrderModel

    def get(self, value: int) -> int:
        total = 0
        return total

    def list(self, value: int) -> int:
        total = 0
        return total

    def create(self, value: int) -> int:
        total = 0
        return total

    def update(self, value: int) -> int:
        total = 0
        return total

    def delete(self, value: int) -> int:
        total = 0
        return total

    def search(self, value: int) -> int:
        total = 0
        return total

    def archive(self, value: int) -> int:
        total = 0
        if value > 30:
            total += 1
        if value > 63:
            total += 3
        return total
