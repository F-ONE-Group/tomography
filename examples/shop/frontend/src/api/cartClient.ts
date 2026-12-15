export interface Cart {
  id: string
}

export async function fetchCarts(): Promise<Cart[]> {
  const response = await fetch('/api/cart/list')
  return response.ok ? response.json() : []
}
