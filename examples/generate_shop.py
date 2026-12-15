"""Generates examples/shop: a synthetic full-stack app with known, planted deviations.

The code only has to parse, since Tomography never runs it. Output is deterministic and
checked in. Its map, examples/shop/tomography.yaml, is written by hand and stays as it is.

    python examples/generate_shop.py
"""
from __future__ import annotations

import json
import random
import shutil
from pathlib import Path

OUT = Path(__file__).parent / "shop"

# entity -> how many operations it has, which drives file size and building footprint
ENTITIES = {
    "product": 9, "order": 14, "customer": 7, "invoice": 5, "cart": 6, "payment": 8,
    "shipment": 4, "inventory": 10, "coupon": 3, "review": 3, "supplier": 2, "refund": 4,
}
OPS = ["get", "list", "create", "update", "delete", "search", "archive", "restore", "count",
       "export", "merge", "split", "validate", "summarize"]


def camel(entity: str) -> str:
    return entity.capitalize()


def body(rng: random.Random, branches: int, indent: str) -> str:
    """Function body with exactly `branches` decision points."""
    lines = [f"{indent}total = 0"]
    for i in range(branches):
        lines += [f"{indent}if value > {rng.randint(1, 99)}:", f"{indent}    total += {rng.randint(1, 9)}"]
    lines.append(f"{indent}return total")
    return "\n".join(lines)


def endpoint(entity: str, n: int, rng: random.Random) -> str:
    cls = f"{camel(entity)}Handler"
    routes = "\n\n\n".join(
        f'@router.get("/{entity}/{op}")\ndef {op}_{entity}(value: int = 0) -> {camel(entity)}Dto:\n'
        f"    return {cls}().{op}(value)"
        for op in OPS[:n]
    )
    return (f"from fastapi import APIRouter\n\nfrom app.handlers.{entity}_handler import {cls}\n"
            f"from app.types.{entity}_types import {camel(entity)}Dto\n\nrouter = APIRouter()\n\n\n{routes}\n")


def handler(entity: str, n: int, rng: random.Random) -> str:
    repo = f"{camel(entity)}Repo"
    methods = "\n\n".join(
        f"    def {op}(self, value: int) -> int:\n{body(rng, rng.randint(0, 4), ' ' * 8)}" for op in OPS[:n]
    )
    return (f"from app.config.settings import SETTINGS\nfrom app.repos.{entity}_repo import {repo}\n"
            f"from app.types.{entity}_types import {camel(entity)}Status\n\n\n"
            f'class {camel(entity)}Handler:\n    """Business rules for {entity}."""\n\n'
            f"    def __init__(self) -> None:\n        self.repo = {repo}()\n\n{methods}\n")


def repo(entity: str, n: int, rng: random.Random) -> str:
    methods = "\n\n".join(
        f"    def {op}(self, value: int) -> int:\n{body(rng, rng.randint(0, 2), ' ' * 8)}" for op in OPS[:max(2, n // 2)]
    )
    return (f"from app.models.{entity}_model import {camel(entity)}Model\n\n\n"
            f"class {camel(entity)}Repo:\n    model = {camel(entity)}Model\n\n{methods}\n")


def model(entity: str, n: int) -> str:
    columns = "\n".join(f"    field_{i}: Mapped[str] = mapped_column()" for i in range(n + 2))
    return (f"from sqlalchemy.orm import Mapped, mapped_column\n\nfrom app.types.{entity}_types import {camel(entity)}Status\n\n\n"
            f'class {camel(entity)}Model:\n    __tablename__ = "{entity}"\n    status: {camel(entity)}Status\n{columns}\n')


def types_file(entity: str, n: int) -> str:
    fields = "\n".join(f"    field_{i}: str" for i in range(n))
    return (f"from dataclasses import dataclass\nfrom enum import Enum\n\n\n"
            f'class {camel(entity)}Status(Enum):\n    ACTIVE = "active"\n    CLOSED = "closed"\n\n\n'
            f"@dataclass\nclass {camel(entity)}Dto:\n{fields}\n")


def plant_deviations(files: dict[str, str]) -> None:
    def prepend(path: str, text: str) -> None:
        files[path] = text + files[path]

    # Endpoint bypasses the handler layer and talks to the database itself.
    prepend("app/api/order_endpoint.py", "from sqlalchemy import select\n\nfrom app.repos.order_repo import OrderRepo\n")
    # Layers pointing upward.
    prepend("app/repos/product_repo.py", "from app.handlers.product_handler import ProductHandler\n")
    prepend("app/models/customer_model.py", "from app.handlers.customer_handler import CustomerHandler\n")
    prepend("app/types/invoice_types.py", "from app.models.invoice_model import InvoiceModel\n")
    prepend("app/config/settings.py", "from app.api.cart_endpoint import router\n")
    # Runtime cycle inside a module, and a type-only import that isn't one.
    prepend("app/handlers/order_handler.py", "from app.handlers.payment_handler import PaymentHandler\n")
    prepend("app/handlers/payment_handler.py", "from app.handlers.order_handler import OrderHandler\n")
    prepend("app/repos/refund_repo.py",
            "from typing import TYPE_CHECKING\n\nif TYPE_CHECKING:\n    from app.handlers.refund_handler import RefundHandler\n")
    # Two exported classes, one badly named.
    files["app/handlers/payment_handler.py"] += '\n\nclass PaymentService:\n    """Should have been its own handler."""\n\n    def charge(self) -> None:\n        pass\n'
    # Exported helper function in a repo.
    files["app/repos/shipment_repo.py"] += "\n\ndef shipment_cost(weight: int) -> int:\n    return weight * 2\n"
    # Misnamed file.
    files["app/handlers/coupon_logic.py"] = files.pop("app/handlers/coupon_handler.py")
    files["app/api/coupon_endpoint.py"] = files["app/api/coupon_endpoint.py"].replace(
        "app.handlers.coupon_handler", "app.handlers.coupon_logic")
    # Long, complicated function.
    branches = "\n".join(f"        if level > {i}:\n            level -= {i + 1}" for i in range(24))
    files["app/handlers/inventory_handler.py"] += (
        f"\n    def rebalance(self, level: int) -> int:\n{branches}\n        return level\n")
    # Code that belongs to nothing on the map, wired into something that does.
    files["app/legacy/report_utils.py"] = ("from app.repos.invoice_repo import InvoiceRepo\n\n\n"
                                           "def monthly_report() -> list[int]:\n    return []\n")
    prepend("app/handlers/invoice_handler.py", "from app.legacy.report_utils import monthly_report\n")
    files["scripts/seed_db.py"] = ("from app.repos.product_repo import ProductRepo\n\n\n"
                                   "def main() -> None:\n    ProductRepo()\n")
    files["scripts/rotate_keys.py"] = "def main() -> None:\n    pass\n"


PRIMITIVES = ["Button", "Input", "Badge", "Card", "Table", "Dialog"]
LAYOUTS = ["Stack", "Grid", "Panel"]
FRONTEND_ENTITIES = ["product", "order", "customer", "invoice", "cart"]


def component(name: str, imports: list[str], branches: int, rng: random.Random) -> str:
    lines = "".join(f"  if (props.value > {rng.randint(1, 99)}) return null\n" for _ in range(branches))
    return ("".join(f"{line}\n" for line in imports)
            + f"\nexport function {name}(props: {{ value: number }}) {{\n{lines}  return <div>{{props.value}}</div>\n}}\n")


def css_module(name: str, n: int) -> str:
    return f"/* {name} */\n" + "".join(f".part{i} {{\n  color: inherit;\n}}\n\n" for i in range(n))


def frontend(rng: random.Random) -> dict[str, str]:
    root = "frontend/src"
    files: dict[str, str] = {}
    for name in PRIMITIVES:
        files[f"{root}/components/primitives/{name}.tsx"] = component(
            name, [f"import styles from './{name}.module.css'"], rng.randint(0, 3), rng)
        files[f"{root}/components/primitives/{name}.module.css"] = css_module(name, rng.randint(2, 9))
    for name in LAYOUTS:
        files[f"{root}/components/layout/{name}.tsx"] = component(
            name, [f"import styles from './{name}.module.css'"], rng.randint(0, 2), rng)
        files[f"{root}/components/layout/{name}.module.css"] = css_module(name, rng.randint(2, 5))
    for entity in FRONTEND_ENTITIES:
        cap = camel(entity)
        files[f"{root}/api/{entity}Client.ts"] = (
            f"export interface {cap} {{\n  id: string\n}}\n\n"
            f"export async function fetch{cap}s(): Promise<{cap}[]> {{\n"
            f"  const response = await fetch('/api/{entity}/list')\n  return response.ok ? response.json() : []\n}}\n")
        files[f"{root}/collections/{entity}Collection.ts"] = (
            f"import {{ createCollection }} from '@tanstack/react-db'\n"
            f"import {{ fetch{cap}s }} from '../api/{entity}Client'\n\n"
            f"export const {entity}Collection = createCollection({{\n  getKey: (row: {{ id: string }}) => row.id,\n"
            f"  sync: async () => fetch{cap}s(),\n}})\n")
        files[f"{root}/components/composed/{cap}Card.tsx"] = component(f"{cap}Card", [
            "import { Card } from '../primitives/Card'",
            "import { Stack } from '../layout/Stack'",
            f"import {{ {entity}Collection }} from '../../collections/{entity}Collection'",
            f"import styles from './{cap}Card.module.css'",
        ], rng.randint(1, 5), rng)
        files[f"{root}/components/composed/{cap}Card.module.css"] = css_module(f"{cap}Card", rng.randint(2, 6))
        files[f"{root}/routes/{entity}.tsx"] = component(f"{cap}Route", [
            f"import {{ {cap}Card }} from '../components/composed/{cap}Card'",
            "import { Panel } from '../components/layout/Panel'",
            "import { Button } from '../components/primitives/Button'",
            f"import {{ {entity}Collection }} from '../collections/{entity}Collection'",
        ], rng.randint(1, 6), rng)
    files[f"{root}/routes/index.tsx"] = (
        "import { lazy } from 'react'\n\n"
        + "".join(f"export const {camel(e)}Page = lazy(() => import('./{e}'))\n" for e in FRONTEND_ENTITIES))

    def prepend(path: str, text: str) -> None:
        files[f"{root}/{path}"] = text + files[f"{root}/{path}"]

    # Layers pointing the wrong way, one of them only for a type.
    prepend("components/primitives/Badge.tsx", "import { OrderCard } from '../composed/OrderCard'\n")
    prepend("components/layout/Grid.tsx", "import { cartCollection } from '../../collections/cartCollection'\n")
    prepend("collections/orderCollection.ts", "import type { OrderRoute } from '../routes/order'\n")
    # A composed component skips the collections and calls the API itself.
    prepend("components/composed/CustomerCard.tsx", "import { fetchCustomers } from '../../api/customerClient'\n")
    # Runtime cycle inside a module.
    prepend("components/composed/InvoiceCard.tsx", "import { CartCard } from './CartCard'\n")
    prepend("components/composed/CartCard.tsx", "import { InvoiceCard } from './InvoiceCard'\n")
    # Long, complicated component.
    conditions = "".join(f"  if (props.value > {i}) return <div>{i}</div>\n" for i in range(24))
    files[f"{root}/routes/checkout.tsx"] = (
        f"export function CheckoutRoute(props: {{ value: number }}) {{\n{conditions}  return null\n}}\n")
    # Not on the map: a plain stylesheet, and the app's entry point.
    files[f"{root}/theme.css"] = ":root {\n  color-scheme: dark;\n}\n"
    files[f"{root}/main.tsx"] = ("import { createRoot } from 'react-dom/client'\n"
                                 "import { OrderRoute } from './routes/order'\nimport './theme.css'\n\n"
                                 "createRoot(document.body).render(<OrderRoute value={1} />)\n")
    return files


def generate() -> dict[str, str]:
    rng = random.Random(7)
    files: dict[str, str] = {
        "app/__init__.py": "",
        "app/config/__init__.py": "",
        "app/config/settings.py": 'SETTINGS = {"debug": False, "page_size": 50}\n',
        "app/config/database.py": 'DATABASE_URL = "sqlite:///shop.db"\n',
        "app/config/logging.py": 'LEVEL = "INFO"\n',
    }
    for package in ("api", "handlers", "repos", "models", "types"):
        files[f"app/{package}/__init__.py"] = ""
    for entity, n in ENTITIES.items():
        files[f"app/api/{entity}_endpoint.py"] = endpoint(entity, n, rng)
        files[f"app/handlers/{entity}_handler.py"] = handler(entity, n, rng)
        files[f"app/repos/{entity}_repo.py"] = repo(entity, n, rng)
        files[f"app/models/{entity}_model.py"] = model(entity, n)
        files[f"app/types/{entity}_types.py"] = types_file(entity, n)
    plant_deviations(files)
    files.update(frontend(rng))
    return files


def coverage(files: dict[str, str]) -> str:
    """What a test run might have measured: the share of each backend file's lines its tests reach."""
    rng = random.Random(11)
    measured = [{"of": f"file:{path}", "title": "Test coverage", "measured_at": "2026-12-01",
                 "numbers": [{"label": "coverage", "value": rng.randrange(35, 100), "unit": "%"}]}
                for path in sorted(files) if path.startswith(("app/handlers/", "app/repos/", "app/api/")) and not path.endswith("__init__.py")]
    measured.append({"of": "module:handlers", "title": "Test run", "measured_at": "2026-12-01",
                     "numbers": [{"label": "tests", "value": 148}, {"label": "failing", "value": 2, "bad": True}]})
    return json.dumps({"measurements": measured}, indent=1) + "\n"


def main() -> None:
    # Only what this script writes is replaced: the map beside it is written by hand.
    for generated in ("app", "frontend", "scripts", "measurements"):
        shutil.rmtree(OUT / generated, ignore_errors=True)
    files = generate()
    files["measurements/coverage.json"] = coverage(files)
    for rel, text in files.items():
        path = OUT / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, "utf-8", newline="\n")


if __name__ == "__main__":
    main()
