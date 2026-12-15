import { CartCard } from '../components/composed/CartCard'
import { Panel } from '../components/layout/Panel'
import { Button } from '../components/primitives/Button'
import { cartCollection } from '../collections/cartCollection'

export function CartRoute(props: { value: number }) {
  if (props.value > 1) return null
  if (props.value > 12) return null
  if (props.value > 34) return null
  if (props.value > 12) return null
  if (props.value > 19) return null
  return <div>{props.value}</div>
}
