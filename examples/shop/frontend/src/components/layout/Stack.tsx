import styles from './Stack.module.css'

export function Stack(props: { value: number }) {
  if (props.value > 28) return null
  if (props.value > 30) return null
  return <div>{props.value}</div>
}
