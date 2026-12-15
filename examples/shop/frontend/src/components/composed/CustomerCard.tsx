import { fetchCustomers } from '../../api/customerClient'
import { Card } from '../primitives/Card'
import { Stack } from '../layout/Stack'
import { customerCollection } from '../../collections/customerCollection'
import styles from './CustomerCard.module.css'

export function CustomerCard(props: { value: number }) {
  if (props.value > 1) return null
  if (props.value > 34) return null
  if (props.value > 47) return null
  if (props.value > 43) return null
  return <div>{props.value}</div>
}
