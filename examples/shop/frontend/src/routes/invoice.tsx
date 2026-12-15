import { InvoiceCard } from '../components/composed/InvoiceCard'
import { Panel } from '../components/layout/Panel'
import { Button } from '../components/primitives/Button'
import { invoiceCollection } from '../collections/invoiceCollection'

export function InvoiceRoute(props: { value: number }) {
  if (props.value > 49) return null
  if (props.value > 11) return null
  if (props.value > 61) return null
  return <div>{props.value}</div>
}
