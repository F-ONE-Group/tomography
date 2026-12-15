import { OrderCard } from '../composed/OrderCard'
import styles from './Badge.module.css'

export function Badge(props: { value: number }) {
  return <div>{props.value}</div>
}
