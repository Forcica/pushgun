import type { Page } from '@playwright/test'
import { expect, test } from './base.ts'
import { chercherLesDoublons } from './gestes.ts'
import { ecran } from './outils.ts'

const SIGNES = /[\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/

const restes = (page: Page) =>
  page.evaluate((source) => {
    const signes = new RegExp(source)
    const trouves: string[] = []
    const marche = document.createTreeWalker(document.documentElement, NodeFilter.SHOW_ALL)
    while (marche.nextNode()) {
      const noeud = marche.currentNode
      const textes =
        noeud instanceof Element
          ? [...noeud.attributes].map((a) => a.value)
          : [noeud.textContent ?? '']
      if (noeud instanceof HTMLInputElement || noeud instanceof HTMLTextAreaElement)
        textes.push(noeud.value)
      for (const texte of textes)
        if (signes.test(texte))
          trouves.push(`${noeud.parentElement?.className} ${JSON.stringify(texte)}`)
    }
    return [...new Set(trouves)]
  }, SIGNES.source)

for (const scene of ['jour', 'etats', 'choix', 'dates-partiel', 'doublons', 'doublons-illisibles'])
  test(`aucun nom ne retourne l’écran : ${scene}`, async ({ page }) => {
    test.setTimeout(90_000)
    const e = ecran(page)
    await page.goto(`/?scene=${scene}&vitesse=12&langue=fr&invisibles`)
    await expect(e.titre).toBeVisible()
    if (scene.startsWith('doublons')) await chercherLesDoublons(e)
    await expect(page.locator('body')).toContainText('<U+202E>')

    const contents = e.contents.getByRole('option')
    const nombre = await contents.count()
    for (let i = 0; i < nombre; i++) {
      await contents.nth(i).click()
      for (const onglet of await page.getByRole('tab').all()) {
        await onglet.click()
        const lignes = page.locator('.milieu [role=option]')
        for (let j = 0; j < Math.min(12, await lignes.count()); j++) {
          await lignes.nth(j).click()
          await page.waitForTimeout(30)
          expect(await restes(page)).toEqual([])
        }
        const voir = page.locator('.agir').getByRole('button', { name: 'Voir', exact: true })
        for (const bouton of await voir.all()) await bouton.click()
        expect(await restes(page)).toEqual([])
      }
    }
    await contents.first().locator('b').hover()
    await page.waitForTimeout(700)
    expect(await restes(page)).toEqual([])
  })

for (const cas of [
  'publier',
  'retraits',
  'decoches',
  'telecharger',
  'doublons',
  'resoudre',
  'details',
  'creer',
])
  test(`ni la demande d’un assistant : ${cas}`, async ({ page }) => {
    await page.goto(`/?scene=assistant-${cas}&vitesse=12&langue=fr&invisibles`)
    await expect(page.locator('.accord .plein')).toBeEnabled()
    expect(await restes(page)).toEqual([])
  })

test('ni les boîtes', async ({ page }) => {
  const e = ecran(page)
  await page.goto('/?scene=etats&vitesse=12&langue=fr&invisibles')
  await expect(e.titre).toBeVisible()
  await e.tout.click()
  await expect(e.boite).toBeVisible()
  expect(await restes(page)).toEqual([])
  await e.dansLaBoite('commun.annuler').click()
  await e.content('Château').click()
  await e.bouton('agir.deja_en_ligne').click()
  await expect(e.boite.getByRole('option').first()).toBeVisible()
  expect(await restes(page)).toEqual([])
  await e.dansLaBoite('commun.annuler').click()
  await e.bouton('gauche.reglages').click()
  await e.dansLaBoite('assistant.regler').click()
  await e.boite.locator('[value=autoriser]').check()
  await expect(e.boite.getByRole('checkbox').first()).toBeVisible()
  expect(await restes(page)).toEqual([])
})
