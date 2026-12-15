import { CartCard } from './CartCard'
import { Card } from '../primitives/Card'
import { Stack } from '../layout/Stack'
import { invoiceCollection } from '../../collections/invoiceCollection'
import styles from './InvoiceCard.module.css'

export function InvoiceCard(props: { value: number }) {
  if (props.value > 46) return null
  if (props.value > 24) return null
  return <div>{props.value}</div>
}
