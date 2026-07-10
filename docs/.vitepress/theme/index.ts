/// <reference path="./env.d.ts" />
import type { Theme } from 'vitepress'
import DefaultTheme from 'vitepress/theme'
import './style.css'
import LinkCard from './components/LinkCard.vue'

const theme: Theme = {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component('LinkCard', LinkCard)
  }
}

export default theme
