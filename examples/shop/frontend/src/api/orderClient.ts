export interface Order {
  id: string
}

export async function fetchOrders(): Promise<Order[]> {
  const response = await fetch('/api/order/list')
  return response.ok ? response.json() : []
}
