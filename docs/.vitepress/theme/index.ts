/// <reference path="./env.d.ts" />
import type { Theme } from 'vitepress'
import DefaultTheme, { VPTeamMembers } from 'vitepress/theme'
import './style.css'
import ExampleLinkCard from './components/examples/ExampleLinkCard.vue'

const theme: Theme = {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component('VPTeamMembers', VPTeamMembers),
    app.component('ExampleLinkCard', ExampleLinkCard)
  }
}

export default theme
