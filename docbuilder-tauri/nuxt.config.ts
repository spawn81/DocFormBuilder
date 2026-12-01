// https://nuxt.com/docs/api/configuration/nuxt-config
export default defineNuxtConfig({
  modules: [
    '@nuxt/eslint',
    '@nuxt/ui'
  ],

  ssr: false,

  devtools: {
    enabled: true
  },

  css: ['~/assets/css/main.css'],

  ui: {
    eslint: {
      rules: {
        'no-unknown-classes': 'error',
        'no-conflicting-classes': 'error',
        'no-palette-colors': 'error'
      }
    }
  },
  ignore: ['**/src-tauri/**'],
  devServer: {
    host: '127.0.0.1',
    port: 3000
  },

  compatibilityDate: '2026-06-30',
  vite: {
    clearScreen: false,
    optimizeDeps: {
      include: ['pdfjs-dist', '@tauri-apps/api/core', '@tauri-apps/api/webview', '@tauri-apps/api/window', '@tauri-apps/plugin-dialog']
    },
    server: {
      strictPort: true
    }
  },
  hooks: {
    // dati di prova per sviluppare l'interfaccia nel browser: mai nella build
    'nitro:config'(config) {
      if (config.dev) config.publicAssets = [...(config.publicAssets ?? []), { dir: decodeURIComponent(new URL('./dev-fixtures', import.meta.url).pathname), baseURL: '/dev' }]
    }
  },

  eslint: {
    config: {
      stylistic: {
        commaDangle: 'never',
        braceStyle: '1tbs'
      }
    }
  }
})
