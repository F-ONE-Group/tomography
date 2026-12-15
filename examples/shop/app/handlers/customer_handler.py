from app.config.settings import SETTINGS
from app.repos.customer_repo import CustomerRepo
from app.types.customer_types import CustomerStatus


class CustomerHandler:
    """Business rules for customer."""

    def __init__(self) -> None:
        self.repo = CustomerRepo()

    def get(self, value: int) -> int:
        total = 0
        if value > 37:
            total += 1
        if value > 19:
            total += 7
        return total

    def list(self, value: int) -> int:
        total = 0
        if value > 48:
            total += 6
        if value > 17:
            total += 9
        if value > 80:
            total += 1
        if value > 59:
            total += 9
        return total

    def create(self, value: int) -> int:
        total = 0
        if value > 51:
            total += 7
        if value > 51:
            total += 2
        if value > 62:
            total += 7
        return total

    def update(self, value: int) -> int:
        total = 0
        return total

    def delete(self, value: int) -> int:
        total = 0
        if value > 9:
            total += 4
        return total

    def search(self, value: int) -> int:
        total = 0
        if value > 21:
            total += 2
        if value > 44:
            total += 1
        if value > 14:
            total += 1
        return total

    def archive(self, value: int) -> int:
        total = 0
        if value > 20:
            total += 9
        if value > 13:
            total += 6
        if value > 79:
            total += 1
        if value > 10:
            total += 4
        return total
