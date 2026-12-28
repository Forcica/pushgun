import { existsSync, mkdirSync, rmSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { chromium } from '@playwright/test'
import { ecran, fixerLHeure, PORT, type LangueDEssai } from './outils.ts'
import { PRINCIPALES, RARES, type Vue } from './vues.ts'

const [, , ailleurs, filtre = '', format = '', echelle = '1'] = process.argv
const dossier = ailleurs ?? fileURLToPath(new URL('../../docs/captures', import.meta.url))
const chrome = process.env.CHROME ?? '/usr/bin/google-chrome'

const TOUTES = [...PRINCIPALES, ...RARES]
const SERIES: { langue: LangueDEssai; taille: [number, number]; vues: Vue[] }[] = [
  { langue: 'fr', taille: [1280, 800], vues: TOUTES },
  { langue: 'en', taille: [1280, 800], vues: PRINCIPALES },
  { langue: 'longue', taille: [1000, 640], vues: PRINCIPALES },
]

const navigateur = await chromium.launch(
  existsSync(chrome) ? { executablePath: chrome } : { channel: 'chrome' },
)
for (const { langue, taille, vues } of SERIES) {
  const [width, height] = format ? format.split('x').map(Number) : taille
  const la = `${dossier}/${langue}`
  if (!ailleurs) rmSync(la, { recursive: true, force: true })
  mkdirSync(la, { recursive: true })
  for (const [rang, { nom, scene, faire }] of (ailleurs ? TOUTES : vues).entries()) {
    if (filtre && !new RegExp(filtre).test(`${langue}/${nom}`)) continue
    const page = await navigateur.newPage({
      baseURL: `http://localhost:${PORT}`,
      viewport: { width: width!, height: height! },
      deviceScaleFactor: Number(echelle),
    })
    page.on('pageerror', (erreur) => console.error(`${langue}/${nom} : ${erreur.message}`))
    await fixerLHeure(page)
    const e = ecran(page, langue)
    page.setDefaultTimeout(8000)
    await e.ouvrir(scene)
    await faire?.(e)
    await page.mouse.move(width! / 2, 14)
    await page.waitForTimeout(350)
    await page.waitForFunction(() => !document.querySelector('[data-retenu]'))
    await page.screenshot({ path: `${la}/${String(rang + 1).padStart(2, '0')}-${nom}.png` })
    await page.close()
  }
}
await navigateur.close()
