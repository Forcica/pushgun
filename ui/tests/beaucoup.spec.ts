import { expect, test } from './base.ts'

test.describe('beaucoup', () => {
  test('300 Contents : « Pas sur ce PC » est replié, et s’ouvre', async ({ e }) => {
    await e.ouvrir('trois-cents')
    const titre = e.contents.getByRole('option', { name: 'Pas sur ce PC' })
    await expect(titre).toContainText('286')
    await titre.click()
    await e.contents.press('End')
    await expect(e.contents.getByRole('option').last()).toBeInViewport()
    expect(await e.contents.getByRole('option').count()).toBeLessThan(60)
    const demandees = (await e.appels('demanderImages')).flatMap(([ids]) => ids as string[])
    expect(demandees.length).toBeLessThan(150)
    expect(new Set(demandees).size).toBe(demandees.length)
  })

  test('10 000 fichiers restent fluides', async ({ e }) => {
    await e.ouvrir('enorme')
    await e.content('Véhicules').click()
    await expect(e.bouton('agir.publier', { n: 10_000 })).toBeVisible()
    expect(await e.fichiers.getByRole('option').count()).toBeLessThan(80)
    const lentes = await e.fichiers.evaluate(async (liste) => {
      const durees: number[] = []
      let avant = performance.now()
      for (let i = 0; i <= 60; i++) {
        liste.scrollTop = (liste.scrollHeight * i) / 60
        await new Promise(requestAnimationFrame)
        durees.push(performance.now() - avant)
        avant = performance.now()
      }
      return durees.slice(1).filter((ms) => ms > 100).length
    })
    expect(lentes).toBeLessThan(4)
    await e.fichiers.press('Home')
    const debut = Date.now()
    await e.fichiers
      .getByRole('option', { name: /^Textures/ })
      .locator('[data-coche]')
      .click()
    await expect(e.bouton('agir.publier', { n: 7196 })).toBeVisible()
    expect(Date.now() - debut).toBeLessThan(1500)
  })
})
