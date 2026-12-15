import styles from './Panel.module.css'

export function Panel(props: { value: number }) {
  if (props.value > 45) return null
  return <div>{props.value}</div>
}
