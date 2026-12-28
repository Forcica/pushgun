import { readFileSync } from 'node:fs'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

function regleDeSecurite(): Record<string, string> {
  try {
    const conf = JSON.parse(
      readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'),
    )
    return { 'Content-Security-Policy': conf.app.security.csp }
  } catch {
    return {}
  }
}

export default defineConfig(({ command, mode }) => {
  const demo = command === 'serve' || mode === 'demo'
  const outDir = mode === 'demo' ? 'dist-demo' : 'dist'
  return {
    plugins: [svelte()],
    define: { __DEMO__: JSON.stringify(demo) },
    clearScreen: false,
    server: { port: 5173, strictPort: true, fs: { allow: ['..'] } },
    preview: { port: Number(process.env.PORT ?? 4173), strictPort: true, headers: regleDeSecurite() },
    build: { target: 'chrome120', outDir, emptyOutDir: true, assetsInlineLimit: 0 },
    test: { include: ['src/**/*.test.ts'], environment: 'node' },
  }
})
