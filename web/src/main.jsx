import React from 'react'
import { createRoot } from 'react-dom/client'
import 'tea-component/dist/themes/default-light.css'
import 'tea-component/dist/themes/default-dark.css'
import 'tea-component/dist/tea-themeable.css'
import './index.css'
import App from './App'

createRoot(document.getElementById('root')).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
)
