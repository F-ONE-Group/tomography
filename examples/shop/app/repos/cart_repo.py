from app.models.cart_model import CartModel


class CartRepo:
    model = CartModel

    def get(self, value: int) -> int:
        total = 0
        if value > 84:
            total += 6
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 11:
            total += 2
        if value > 50:
            total += 4
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 23:
            total += 7
        return total
