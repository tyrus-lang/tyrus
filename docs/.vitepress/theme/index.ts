/// <reference path="./env.d.ts" />
import type { Theme } from 'vitepress'
import DefaultTheme, { VPTeamMembers } from 'vitepress/theme'
import './style.css'
import Layout from './Layout.vue'
import ExampleLinkCard from './components/examples/ExampleLinkCard.vue'
import GlowCard from './components/GlowCard.vue'
import TerminalBlock from './components/TerminalBlock.vue'
import StatCounter from './components/StatCounter.vue'
import TyrusFooter from './components/TyrusFooter.vue'

const theme: Theme = {
  extends: DefaultTheme,
  Layout,
  enhanceApp({ app }) {
    app.component('VPTeamMembers', VPTeamMembers),
    app.component('ExampleLinkCard', ExampleLinkCard)
    app.component('GlowCard', GlowCard)
    app.component('TerminalBlock', TerminalBlock)
    app.component('StatCounter', StatCounter)
    app.component('TyrusFooter', TyrusFooter)
  }
}

export default theme
