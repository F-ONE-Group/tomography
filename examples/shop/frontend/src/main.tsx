import { createRoot } from 'react-dom/client'
import { OrderRoute } from './routes/order'
import './theme.css'

createRoot(document.body).render(<OrderRoute value={1} />)
