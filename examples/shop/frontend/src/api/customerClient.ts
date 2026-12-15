export interface Customer {
  id: string
}

export async function fetchCustomers(): Promise<Customer[]> {
  const response = await fetch('/api/customer/list')
  return response.ok ? response.json() : []
}
