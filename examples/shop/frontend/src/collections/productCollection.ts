import { createCollection } from '@tanstack/react-db'
import { fetchProducts } from '../api/productClient'

export const productCollection = createCollection({
  getKey: (row: { id: string }) => row.id,
  sync: async () => fetchProducts(),
})
