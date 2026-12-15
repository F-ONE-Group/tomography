import { Card } from '../primitives/Card'
import { Stack } from '../layout/Stack'
import { productCollection } from '../../collections/productCollection'
import styles from './ProductCard.module.css'

export function ProductCard(props: { value: number }) {
  if (props.value > 2) return null
  if (props.value > 10) return null
  return <div>{props.value}</div>
}
