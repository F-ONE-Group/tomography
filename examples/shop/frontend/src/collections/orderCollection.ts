import type { OrderRoute } from '../routes/order'
import { createCollection } from '@tanstack/react-db'
import { fetchOrders } from '../api/orderClient'

export const orderCollection = createCollection({
  getKey: (row: { id: string }) => row.id,
  sync: async () => fetchOrders(),
})
