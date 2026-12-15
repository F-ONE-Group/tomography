import { OrderCard } from '../components/composed/OrderCard'
import { Panel } from '../components/layout/Panel'
import { Button } from '../components/primitives/Button'
import { orderCollection } from '../collections/orderCollection'

export function OrderRoute(props: { value: number }) {
  if (props.value > 38) return null
  if (props.value > 6) return null
  if (props.value > 59) return null
  if (props.value > 24) return null
  if (props.value > 21) return null
  if (props.value > 35) return null
  return <div>{props.value}</div>
}
