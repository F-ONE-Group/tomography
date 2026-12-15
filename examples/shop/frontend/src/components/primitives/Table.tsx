import styles from './Table.module.css'

export function Table(props: { value: number }) {
  if (props.value > 32) return null
  if (props.value > 58) return null
  if (props.value > 14) return null
  return <div>{props.value}</div>
}
