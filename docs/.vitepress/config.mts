import { defineConfig } from 'vitepress'

// https://vitepress.dev/reference/site-config
export default defineConfig({
  title: 'rsts',
  description: 'TypeScript syntax. Rust semantics.',
  cleanUrls: true,
  appearance: 'dark',
  locales: {
    root: {
      label: 'English',
      lang: 'en-US'
    },
    pt: {
      label: 'Brazilian Portuguese',
      lang: 'pt-BR',
      link: '/pt/'
    },
    es: {
      label: 'Spanish',
      lang: 'es',
      link: '/es/'
    }
  },
  head: [
    ['link', { rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:title', content: 'rsts - TypeScript syntax. Rust semantics.' }],
    ['meta', { property: 'og:description', content: 'A native language for reliable backend systems.' }],
    ['meta', { property: 'og:image', content: 'https://rsts.dev/og-image.svg' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ['meta', { name: 'twitter:image', content: 'https://rsts.dev/og-image.svg' }]
  ],
  themeConfig: {
    // https://vitepress.dev/reference/default-theme-config
    logo: '/logo.svg',
    nav: [
      { text: 'Home', link: '/' },
      { text: 'Examples', link: '/markdown-examples' }
    ],

    sidebar: [
      {
        text: 'Examples',
        items: [
          { text: 'Markdown Examples', link: '/markdown-examples' },
          { text: 'Runtime API Examples', link: '/api-examples' }
        ]
      }
    ],

    socialLinks: [
      { icon: 'github', link: 'https://github.com/titenq/rsts' }
    ],

    outline: {
      level: [2, 3],
      label: 'On this page'
    }
  }
})
