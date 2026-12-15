import { InvoiceCard } from './InvoiceCard'
import { Card } from '../primitives/Card'
import { Stack } from '../layout/Stack'
import { cartCollection } from '../../collections/cartCollection'
import styles from './CartCard.module.css'

export function CartCard(props: { value: number }) {
  if (props.value > 65) return null
  if (props.value > 84) return null
  if (props.value > 26) return null
  return <div>{props.value}</div>
}
