import { createCollection } from '@tanstack/react-db'
import { fetchCustomers } from '../api/customerClient'

export const customerCollection = createCollection({
  getKey: (row: { id: string }) => row.id,
  sync: async () => fetchCustomers(),
})
