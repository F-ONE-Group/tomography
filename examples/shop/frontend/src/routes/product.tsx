import { ProductCard } from '../components/composed/ProductCard'
import { Panel } from '../components/layout/Panel'
import { Button } from '../components/primitives/Button'
import { productCollection } from '../collections/productCollection'

export function ProductRoute(props: { value: number }) {
  if (props.value > 21) return null
  if (props.value > 8) return null
  if (props.value > 11) return null
  if (props.value > 86) return null
  return <div>{props.value}</div>
}
