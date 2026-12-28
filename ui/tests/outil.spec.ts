import { expect, test } from './base.ts'

test.describe('l’outil', () => {
  test('le mode lecture montre tout et n’écrit rien', async ({ e }) => {
    await e.ouvrir('lecture')
    await expect(e.page.getByText(e.dit('bande.lecture'))).toBeVisible()
    const publier = e.bouton('agir.publier', { n: 9 })
    await expect(publier).toHaveAttribute('aria-disabled', 'true')
    await expect(publier).toHaveAccessibleDescription(e.dit('commun.mode_lecture'))
    await publier.click({ force: true })
    await e.page.keyboard.press('Control+Enter')
    await e.content('Sons').click()
    await e.bouton('agir.telecharger', { n: 6 }).click({ force: true })
    await e.content('Map rp_harbor').click()
    await e.bouton('choix.garder_la_mienne').click()
    await e.page.locator('[data-principal]').click({ force: true })
    await e.onglet('fiche').click()
    await expect(e.bouton('fiche.changer_image')).toHaveAttribute('aria-disabled', 'true')
    await e.tout.click()
    await e.dansLaBoite('tout.lancer').click({ force: true })
    for (const nom of ['publier', 'recuperer', 'resoudre', 'modifierFiche', 'creerContent'])
      expect(await e.appels(nom), nom).toHaveLength(0)
  })

  test('sans Steam, l’écran reste lisible et le dit une fois', async ({ e }) => {
    await e.ouvrir('sans-steam')
    await expect(e.page.getByRole('alert')).toHaveCount(1)
    await expect(e.bouton('agir.publier', { n: 9 })).toBeDisabled()
    await e.bouton('bande.ouvrir_steam').click()
    await expect(e.bouton('agir.publier', { n: 9 })).toBeEnabled()
    await expect(e.page.getByRole('alert')).toHaveCount(0)
  })

  test('fermer pendant un envoi prévient, puis finit le travail', async ({ e }) => {
    await e.ouvrir('jour', 1)
    await e.bouton('agir.publier', { n: 9 }).click()
    await e.bouton('commun.fermer').click()
    await e.dansLaBoite('quitter.rester').click()
    await expect(e.boite).toHaveCount(0)
    await e.bouton('commun.fermer').click()
    await e.dansLaBoite('quitter.fermer').click()
    await expect.poll(() => e.appels('quitter')).toEqual([[true]])
  })

  test('arrêter un téléchargement en cours', async ({ e }) => {
    await e.ouvrir('jour', 1)
    await e.aller('Ancienne map')
    await e.bouton('agir.telecharger_dans').click()
    await e.bouton('agir.annuler').click()
    await expect(e.page.getByRole('progressbar')).toHaveCount(0)
    await expect.poll(() => e.appels('annulerTache')).toHaveLength(1)
  })

  test('la fenêtre revient sur le Content qui a échoué', async ({ e }) => {
    await e.ouvrir('montrer-envois', 2)
    await e.content('Véhicules').click()
    await expect(e.titre).toHaveText('Armes')
    await expect(e.etat).toHaveText("La publication n'est pas passée.")
  })

  test('des dates impossibles et des mots sans fin ne cassent rien', async ({ e }) => {
    await e.page.setViewportSize({ width: 1000, height: 640 })
    await e.ouvrir('abimes')
    await e.deplier()
    for (const nom of ['Sons', 'Véhicules', 'Interface', '(Citron)+']) {
      await e.content(nom).click()
      for (const onglet of ['historique', 'fiche', 'changements'] as const)
        await e.onglet(onglet).click()
      await expect(e.page.locator('body')).not.toContainText(/NaN|Invalid|1970|undefined|null/)
    }
    const deborde = await e.page.evaluate(
      () =>
        document.documentElement.scrollWidth > innerWidth || document.body.scrollWidth > innerWidth,
    )
    expect(deborde).toBe(false)
  })
})
