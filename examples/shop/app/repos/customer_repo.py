from app.models.customer_model import CustomerModel


class CustomerRepo:
    model = CustomerModel

    def get(self, value: int) -> int:
        total = 0
        if value > 49:
            total += 3
        if value > 82:
            total += 5
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 78:
            total += 6
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 16:
            total += 2
        return total
