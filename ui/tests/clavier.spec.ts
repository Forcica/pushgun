import { expect, test } from './base.ts'

test.describe('au clavier', () => {
  test('choisir un Content, cocher, publier, sans la souris', async ({ e }) => {
    const { page } = e
    await e.ouvrir('jour')
    await e.contents.focus()
    await page.keyboard.press('End')
    await expect(e.titre).toHaveText('Armes')
    await page.keyboard.press('Enter')
    await page.keyboard.press('End')
    await expect(e.titre).toHaveText('Essai de map')
    await page.keyboard.press('Home')
    await expect(e.titre).toHaveText('Armes')
    await page.keyboard.press('ArrowDown')
    await expect(e.titre).toHaveText('Véhicules')

    for (
      let i = 0;
      i < 12 && !(await e.fichiers.evaluate((n) => n === document.activeElement));
      i++
    )
      await page.keyboard.press('Tab')
    await expect(e.fichiers).toBeFocused()
    await page.keyboard.press('End')
    await page.keyboard.press('Space')
    await expect(e.fichier('ancien')).toHaveAttribute('aria-checked', 'true')
    await page.keyboard.press('Control+Enter')
    await expect(e.etat).toHaveText("Publié à l'instant.")
  })

  test('les onglets, la recherche, les boîtes', async ({ e }) => {
    const { page } = e
    await e.ouvrir('jour')
    await e.onglet('changements').focus()
    await page.keyboard.press('ArrowRight')
    await expect(e.onglet('historique')).toHaveAttribute('aria-selected', 'true')
    await expect(e.onglet('historique')).toBeFocused()
    await page.keyboard.press('Control+f')
    await page.keyboard.type('mob')
    await expect(e.contents.getByRole('option')).toHaveCount(1)
    await page.keyboard.press('Escape')
    await expect(e.contents.getByRole('option').nth(5)).toBeVisible()

    const ajouter = e.bouton('gauche.ajouter')
    await ajouter.focus()
    await page.keyboard.press('Enter')
    await page.keyboard.press('Enter')
    await expect(e.boite).toBeVisible()
    await page.keyboard.press('Control+Enter')
    expect(await e.appels('publier')).toHaveLength(0)
    await page.keyboard.press('Escape')
    await expect(e.boite).toHaveCount(0)
    await expect(ajouter).toBeFocused()
    await e.verifierDeNouveau()
    await expect.poll(async () => (await e.appels('verifier')).length).toBeGreaterThan(1)
  })

  test('choisir une version', async ({ e }) => {
    const { page } = e
    await e.ouvrir('jour')
    await e.content('Map rp_harbor').click()
    await e.bouton('choix.garder_celle_de', { auteur: 'Léo' }).focus()
    await page.keyboard.press('Enter')
    await page.keyboard.press('Control+Enter')
    await expect(e.etat).toHaveText("À jour, téléchargé à l'instant.")
  })
})
