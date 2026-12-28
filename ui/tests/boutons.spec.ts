import type { Locator, Page } from '@playwright/test'
import { expect, test } from './base.ts'
import { chercherLesDoublons, donnerLaCollection, retirerLesDoublons } from './gestes.ts'
import type { Ecran } from './outils.ts'

test.describe('un bouton ne change jamais de rôle sous la souris', () => {
  test.describe.configure({ retries: 2 })

  const ENVOIS = [
    'publier',
    'recuperer',
    'resoudre',
    'telechargerDans',
    'comparer',
    'annulerTache',
    'reglerCollection',
    'chercherDoublons',
    'retirerDoublons',
    'remettreDoublons',
  ]

  const envois = async (e: Ecran) => {
    const liste = await Promise.all(ENVOIS.map(async (nom) => (await e.appels(nom)).length))
    return liste.reduce((a, b) => a + b, 0)
  }

  const surveiller = (page: Page) =>
    page.evaluate(() => {
      const premier = document.querySelector('[data-principal]')
      const vus = { change: 0, gestes: [] as number[] }
      Object.assign(window, { vus })
      new MutationObserver(() => {
        const bouton = document.querySelector('[data-principal]')
        if (!vus.change && bouton && bouton !== premier) vus.change = performance.now()
      }).observe(document.body, { subtree: true, childList: true })
      for (const nom of ['pointerdown', 'keydown'])
        addEventListener(nom, () => vus.gestes.push(performance.now()), true)
    })

  type Vus = Window & { vus: { change: number; gestes: number[] } }

  const attendre = async (page: Page, ms: number) => {
    await page.waitForFunction(() => (window as unknown as Vus).vus.change > 0)
    await page.evaluate((duree) => {
      const reste = (window as unknown as Vus).vus.change + duree - performance.now()
      return new Promise((suite) => setTimeout(suite, reste))
    }, ms)
  }

  const CHANGEMENTS: [string, string, (e: Ecran) => Promise<unknown>, RegExp][] = [
    ['Vérifier devient Publier', 'a-verifier', async () => {}, /^Publier 9.fichiers$/],
    ['Publier devient Réessayer', 'echec', async () => {}, /^Réessayer$/],
    ['Publier devient Télécharger', 'croise', async () => {}, /^Télécharger fourreau.vtf$/],
    [
      'Télécharger devient Publier',
      'jour',
      async (e) => {
        await e.content('Map rp_harbor').click()
        await e.bouton('choix.garder_la_mienne').click()
      },
      /^Publier 1.fichier$/,
    ],
    ['Chercher devient Retirer', 'doublons', donnerLaCollection, /^Retirer 12.doublons$/],
    ['Retirer devient Aller publier', 'doublons', chercherLesDoublons, /^Aller publier$/],
    ['Aller publier devient Publier', 'doublons', retirerLesDoublons, /^Publier 13.fichiers$/],
    ['Garder les miens devient Publier', 'dates-recents', async () => {}, /^Publier 23.fichiers$/],
  ]

  for (const [quoi, scene, preparer, apres] of CHANGEMENTS)
    for (const vitesse of [1, 12])
      for (const par of ['souris', 'Entrée'] as const)
        test(`${quoi}, vitesse ${vitesse}, ${par}`, async ({ e }) => {
          const { page } = e
          await e.ouvrir(scene, vitesse)
          await preparer(e)
          await expect(e.principal).toBeEnabled()
          const place = (await e.principal.boundingBox())!
          const [x, y] = [place.x + place.width / 2, place.y + place.height / 2]
          const geste = async () => {
            if (par === 'souris') return page.mouse.click(x, y)
            await page.keyboard.press('Enter')
            await page.keyboard.press('Control+Enter')
          }
          const deja = await envois(e)
          await surveiller(page)
          if (par === 'souris') await page.mouse.click(x, y)
          else await e.principal.press('Enter')
          await attendre(page, 300)
          const partis = await envois(e)
          expect(partis - deja).toBe(quoi.startsWith('Aller') ? 0 : 1)
          await expect(e.geste).toHaveText(apres)
          await geste()
          await attendre(page, 900)
          await geste()
          const ecarts = await page.evaluate(() => {
            const { change, gestes } = (window as unknown as Vus).vus
            return gestes.map((g) => g - change).filter((g) => g > 0)
          })
          expect(Math.min(...ecarts)).toBeLessThan(500)
          expect(Math.max(...ecarts)).toBeGreaterThan(890)
          expect(Math.max(...ecarts)).toBeLessThan(1000)
          expect(await envois(e)).toBe(partis)
          await expect(e.principal).toBeEnabled()
          await geste()
          if (apres.test('Aller publier'))
            await expect(e.onglet('changements')).toHaveAttribute('aria-selected', 'true')
          else await expect.poll(() => envois(e)).toBe(partis + 1)
        })

  test('« Arrêter » n’apparaît pas sous un second clic', async ({ e }) => {
    await e.ouvrir('jour', 1)
    const place = (await e.principal.boundingBox())!
    const [x, y] = [place.x + place.width - 12, place.y + place.height / 2]
    await e.page.mouse.click(x, y)
    const arreter = e.bouton('agir.annuler')
    await expect(arreter).toBeVisible()
    await e.page.waitForTimeout(300)
    await e.page.mouse.click(x, y)
    expect(await e.appels('annulerTache')).toHaveLength(0)
  })

  test('choisir soi-même un Content ou un fichier ne fait pas attendre', async ({ e }) => {
    const { page } = e
    const pretApres = (cible: Locator) =>
      cible.evaluate(async (n) => {
        n.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }))
        for (let i = 0; i < 2; i++) await new Promise(requestAnimationFrame)
        return !document.querySelector('[data-principal][data-retenu]')
      })
    await e.ouvrir('a-verifier', 12)
    expect(await pretApres(e.content('Sons'))).toBe(true)
    expect(await pretApres(e.content('Véhicules'))).toBe(true)
    expect(await pretApres(e.content('Armes'))).toBe(true)
    await e.principal.click()
    await expect(e.geste).toHaveText(/^Publier 9.fichiers$/)
    await expect(e.principal).toBeDisabled()
    expect(await pretApres(e.fichier('claymore.vmt'))).toBe(true)
    await expect(page.locator('[data-retenu]')).toHaveCount(0)
  })
})
