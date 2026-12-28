import { readFileSync } from 'node:fs'
import { test as base } from '@playwright/test'
import { ecran, fixerLHeure, type Ecran } from './outils.ts'

export { expect } from '@playwright/test'

export const test = base.extend<{ e: Ecran }>({
  page: async ({ page }, use) => {
    await fixerLHeure(page)
    await use(page)
  },
  e: async ({ page }, use) => {
    const erreurs: string[] = []
    page.on('pageerror', (erreur) => erreurs.push(erreur.message))
    page.on('console', (m) => m.type() === 'error' && erreurs.push(m.text()))
    await use(ecran(page))
    base.expect(erreurs).toEqual([])
  },
})

export const conf = JSON.parse(
  readFileSync(new URL('../../src-tauri/tauri.conf.json', import.meta.url), 'utf8'),
) as { productName: string; version: string }
