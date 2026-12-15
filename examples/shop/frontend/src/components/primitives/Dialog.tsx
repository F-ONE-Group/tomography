import styles from './Dialog.module.css'

export function Dialog(props: { value: number }) {
  if (props.value > 70) return null
  if (props.value > 51) return null
  if (props.value > 65) return null
  return <div>{props.value}</div>
}
