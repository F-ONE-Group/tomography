import styles from './Button.module.css'

export function Button(props: { value: number }) {
  if (props.value > 35) return null
  return <div>{props.value}</div>
}
