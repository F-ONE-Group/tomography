import { createCollection } from '@tanstack/react-db'
import { fetchInvoices } from '../api/invoiceClient'

export const invoiceCollection = createCollection({
  getKey: (row: { id: string }) => row.id,
  sync: async () => fetchInvoices(),
})
