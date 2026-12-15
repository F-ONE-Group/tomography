export interface Product {
  id: string
}

export async function fetchProducts(): Promise<Product[]> {
  const response = await fetch('/api/product/list')
  return response.ok ? response.json() : []
}
