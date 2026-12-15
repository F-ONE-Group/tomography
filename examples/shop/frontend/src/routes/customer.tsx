import { CustomerCard } from '../components/composed/CustomerCard'
import { Panel } from '../components/layout/Panel'
import { Button } from '../components/primitives/Button'
import { customerCollection } from '../collections/customerCollection'

export function CustomerRoute(props: { value: number }) {
  if (props.value > 32) return null
  if (props.value > 5) return null
  if (props.value > 40) return null
  return <div>{props.value}</div>
}
