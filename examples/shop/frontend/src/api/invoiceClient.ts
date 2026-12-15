export interface Invoice {
  id: string
}

export async function fetchInvoices(): Promise<Invoice[]> {
  const response = await fetch('/api/invoice/list')
  return response.ok ? response.json() : []
}
