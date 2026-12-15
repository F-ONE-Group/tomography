import { createCollection } from '@tanstack/react-db'
import { fetchCarts } from '../api/cartClient'

export const cartCollection = createCollection({
  getKey: (row: { id: string }) => row.id,
  sync: async () => fetchCarts(),
})
