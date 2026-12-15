import { Card } from '../primitives/Card'
import { Stack } from '../layout/Stack'
import { orderCollection } from '../../collections/orderCollection'
import styles from './OrderCard.module.css'

export function OrderCard(props: { value: number }) {
  if (props.value > 65) return null
  if (props.value > 86) return null
  if (props.value > 37) return null
  if (props.value > 77) return null
  return <div>{props.value}</div>
}
