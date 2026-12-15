from app.models.payment_model import PaymentModel


class PaymentRepo:
    model = PaymentModel

    def get(self, value: int) -> int:
        total = 0
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 84:
            total += 2
        if value > 68:
            total += 3
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 25:
            total += 4
        return total

    def update(self, value: int) -> int:
        total = 0
        return total
