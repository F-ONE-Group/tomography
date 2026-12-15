// Makes shop.json, the result document the board's browser checks draw. The demo map has no pins, pipelines,
// measurements or meta, so this adds some to its result by hand. From the repo root:
//
//   tomography check --map examples/shop/tomography.yaml --format json > base.json
//   node board/test/fixtures/make-fixture.mjs base.json > board/test/fixtures/shop.json

import { readFileSync } from 'node:fs';

const result = JSON.parse(readFileSync(process.argv[2], 'utf-8'));
const moduleOf = new Map(result.files.map((f) => [f.path, f.module]));
const pin = (id, label, way, side, file, meta = {}) => ({ id, label, way, side, file, module: moduleOf.get(file), meta });
const number = (label, value, unit = '', bad = false) => ({ label, value, unit, bad });
const measured = (of, title, measured_at, numbers, source) => ({ of, title, measured_at, numbers, source });

result.meta = { team: 'Shop platform', repository: 'https://example.com/shop', tags: ['demo', 'fixture'] };

for (const node of result.logical.nodes) {
  if (node.id === 'handlers') node.meta = { owner: 'orders team', on_call: { rota: 'orders', hours: '24/7' } };
}

result.pins = [
  pin('checkout', 'Checkout', 'in', 'top', 'app/api/order_endpoint.py', { protocol: 'https' }),
  pin('webhook', 'Payment webhook', 'in', 'top', 'app/api/refund_endpoint.py'),
  pin('postgres', 'Postgres', 'out', 'bottom', 'app/models/order_model.py', { cluster: 'shop-main', replicas: 2 }),
  pin('ledger', 'Ledger', 'out', 'bottom', 'app/models/refund_model.py'),
  { id: 'browser', label: 'Browser', way: 'in', side: 'top', file: null, module: 'routes', meta: {} },
];

result.pipelines = [
  {
    id: 'fulfilment',
    label: 'Order fulfilment',
    input: 'checkout',
    asks: [{ pin: 'postgres', files: ['app/handlers/shipment_handler.py'] }],
    stages: [
      { id: 'validate', file: 'app/handlers/order_handler.py', meta: { model: 'rules-v3' } },
      { id: 'charge', file: 'app/handlers/payment_handler.py', meta: {} },
      { id: 'ship', file: 'app/handlers/shipment_handler.py', meta: {} },
    ],
    runner: 'app/api/order_endpoint.py',
    files: {
      improvable: ['app/repos/order_repo.py'],
      fixed: ['app/types/order_types.py'],
      guide: ['docs/fulfilment.md'],
    },
    missing: ['docs/fulfilment.md'],
    meta: { evaluation: { command: 'make eval-fulfilment', labels: ['orders'] }, owner: 'orders team' },
  },
  {
    id: 'refunds',
    label: 'Refund triage',
    input: 'webhook',
    asks: [{ pin: 'ledger', files: ['app/repos/refund_repo.py'] }],
    stages: [
      { id: 'classify', file: 'app/repos/refund_repo.py', meta: {} },
      { id: 'settle', file: 'app/repos/payment_repo.py', meta: {} },
    ],
    runner: null,
    files: { prompts: ['app/types/refund_types.py'] },
    missing: [],
    meta: {},
  },
];

// Coverage for the backend, with every third file left unmeasured, and one file measured twice.
const backend = result.files.filter((f) => f.lang === 'python' && f.sloc > 0).map((f) => f.path);
const coverage = backend
  .filter((_, i) => i % 3 !== 2)
  .map((path, i) => measured(`file:${path}`, 'Unit tests', '2026-12-01T09:00+00:00', [number('coverage', (37 * (i + 3)) % 101, '%'), number('tests', 4 + ((i * 7) % 23))], 'reports/coverage.json'));

result.measurements = [
  measured('pipeline:fulfilment', 'Live', '2026-11-26T17:36+00:00', [number('orders processed', 17000), number('corrected by a person', 3, '', true)], 'reports/fulfilment.json'),
  measured('pipeline:fulfilment', 'Replay of its labelled orders', '2026-11-26T18:20+00:00', [number('coverage', 62.5, '%')], 'reports/fulfilment.json'),
  measured('stage:validate', 'Replay of its labelled orders', '2026-11-26T18:20+00:00', [number('lost', 131, '', true)], 'reports/fulfilment.json'),
  measured('stage:charge', 'Replay of its labelled orders', '2026-11-26T18:20+00:00', [number('accepted', 98.2, '%')], 'reports/fulfilment.json'),
  measured('module:handlers', 'Test run', '2026-12-01T09:00+00:00', [number('tests', 212), number('failing', 2, '', true)], 'reports/coverage.json'),
  measured('pin:postgres', 'Last hour', '2026-12-01T10:00+00:00', [number('queries', 48210), number('slow', 12, '', true)], 'reports/postgres.json'),
  ...coverage,
  // Later in the list and older: the board must still show the newer coverage for this file.
  measured(coverage[0].of, 'Unit tests, a week before', '2026-11-24T09:00+00:00', [number('coverage', 12, '%')], 'reports/coverage.json'),
];

// One key to a line, so that a change to the fixture shows up as a change to that part of it.
const lines = Object.entries(result).map(([key, value]) => `${JSON.stringify(key)}:${JSON.stringify(value)}`);
process.stdout.write(`{\n${lines.join(',\n')}\n}\n`);
