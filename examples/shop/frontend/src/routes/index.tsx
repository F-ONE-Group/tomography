import { lazy } from 'react'

export const ProductPage = lazy(() => import('./product'))
export const OrderPage = lazy(() => import('./order'))
export const CustomerPage = lazy(() => import('./customer'))
export const InvoicePage = lazy(() => import('./invoice'))
export const CartPage = lazy(() => import('./cart'))
