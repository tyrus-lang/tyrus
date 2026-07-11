/// <reference path="./env.d.ts" />
import type { Theme } from 'vitepress'
import DefaultTheme from 'vitepress/theme'
import './style.css'
import ExampleLinkCard from './components/examples/ExampleLinkCard.vue'

const theme: Theme = {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component('ExampleLinkCard', ExampleLinkCard)
  }
}

export default theme
