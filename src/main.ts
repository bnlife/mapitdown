import { createApp } from 'vue'
import { createPinia } from 'pinia'
import 'vue-sonner/style.css'
import './styles/global.css'
import 'maplibre-gl/dist/maplibre-gl.css'
import App from './App.vue'
import { log } from './bridge/log'

const app = createApp(App)

app.config.errorHandler = (err, _instance, _info) => {
  log('error', `FE::ERR | vue error: ${err}`)
}

app.use(createPinia())
app.mount('#app')

window.addEventListener('unhandledrejection', (event) => {
  log('error', `FE::ERR | unhandled rejection: ${event.reason}`)
})

window.addEventListener('error', (event) => {
  log('error', `FE::ERR | runtime error: ${event.message}`)
})
