import { existsSync } from 'node:fs'
import { defineConfig } from '@playwright/test'

const PORT = Number(process.env.PORT ?? 4173)
const chrome = process.env.CHROME ?? '/usr/bin/google-chrome'

export default defineConfig({
  testDir: './tests',
  timeout: 30_000,
  workers: 2,
  reporter: 'list',
  outputDir: './tests/.resultats',
  use: {
    baseURL: `http://localhost:${PORT}`,
    viewport: { width: 1280, height: 800 },
    locale: 'fr-FR',
    ...(existsSync(chrome) ? { launchOptions: { executablePath: chrome } } : { channel: 'chrome' }),
  },
  webServer: [
    {
      command: `npm run build:demo && npx vite preview --mode demo --port ${PORT}`,
      url: `http://localhost:${PORT}`,
      reuseExistingServer: true,
    },
    {
      command: `npm run build && npx vite preview --port ${PORT + 1}`,
      url: `http://localhost:${PORT + 1}`,
      reuseExistingServer: true,
    },
  ],
})
