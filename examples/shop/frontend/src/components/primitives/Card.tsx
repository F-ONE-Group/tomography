import styles from './Card.module.css'

export function Card(props: { value: number }) {
  return <div>{props.value}</div>
}
