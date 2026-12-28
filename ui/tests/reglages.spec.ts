import { expect, test } from './base.ts'

test.describe('les réglages', () => {
  test('la langue change tout de suite, sans relancer', async ({ e }) => {
    await e.ouvrir('jour')
    await e.bouton('gauche.reglages').click()
    const langue = e.boite.getByLabel('Langue')
    await expect(langue).toHaveValue('')
    await langue.selectOption('en')
    await expect(e.page.getByRole('heading', { name: 'Settings' })).toBeVisible()
    await expect(e.page.locator('html')).toHaveAttribute('lang', 'en')
    await e.boite.getByLabel('Language').press('Escape')
    await expect(e.page.getByRole('button', { name: 'Publish 9 files' })).toBeVisible()
    await expect(e.page.getByText('1.32 GB of 4 GB')).toBeVisible()
    expect((await e.appel('ecrireReglages'))[0]).toMatchObject({ langue: 'en' })
  })

  test('les réglages citent l’auteur, la licence et le dépôt', async ({ e }) => {
    await e.ouvrir('jour')
    await e.bouton('gauche.reglages').click()
    await expect(e.boite).toContainText('© 2026 Forcica')
    await expect(e.boite).toContainText('GPL-3.0')
    await expect(e.boite).toContainText('github.com/Forcica/pushgun')
  })

  test('un dossier disparu mène aux réglages', async ({ e }) => {
    await e.ouvrir('racine')
    await e.page
      .getByRole('status')
      .getByRole('button', { name: e.dit('gauche.reglages') })
      .click()
    await expect(e.boite).toBeVisible()
  })

  test('ajouter et retirer un dossier dans les réglages', async ({ e }) => {
    await e.ouvrir('jour')
    await e.bouton('gauche.reglages').click()
    await e.choisira('D:\\autres')
    await e.dansLaBoite('reglages.ajouter_dossier').click()
    const retirer = e.dansLaBoite('reglages.retirer_dossier', { dossier: 'D:\\autres' })
    await retirer.click()
    await expect(retirer).toHaveCount(0)
    await expect.poll(async () => (await e.appels('ecrireReglages')).length).toBe(2)
    await expect
      .poll(async () => (await e.appels('ecrireReglages')).at(-1)?.[0])
      .toMatchObject({
        dossiers: ['D:\\contents'],
      })
  })

  test('l’adresse du webhook s’explique', async ({ e }) => {
    await e.ouvrir('jour')
    await e.bouton('gauche.reglages').click()
    await e.dansLaBoite('reglages.discord_aide').click()
    await expect.poll(() => e.appels('ouvrirAideDiscord')).toHaveLength(1)
  })

  test('un dossier ignoré se remet', async ({ e }) => {
    await e.ouvrir('etats')
    await e.aller('Château')
    await e.principal.click()
    await e.dansLaBoite('quel.ignorer').click()
    await expect(e.content('Château')).toHaveCount(0)
    await e.verifierDeNouveau()
    await e.bouton('gauche.reglages').click()
    await expect(e.boite.getByText('Dossiers ignorés')).toBeVisible()
    await e.dansLaBoite('reglages.remettre_dossier', { dossier: 'D:\\contents\\Château' }).click()
    await expect(e.boite.getByText('Dossiers ignorés')).toHaveCount(0)
    await e.page.keyboard.press('Escape')
    await expect(e.content('Château')).toBeVisible()
    const dernier = (await e.appels('enregistrerLiens')).at(-1)![0]
    expect(dernier).toEqual([
      expect.objectContaining({ dossier: 'D:\\contents\\Château', id: null, ignore: false }),
    ])
  })

  test('ignorer puis remettre un dossier reconnu ne le lie jamais', async ({ e }) => {
    await e.ouvrir('reconnu')
    await e.aller('Château')
    await e.principal.click()
    await expect(e.boite.getByRole('option', { name: 'Essai de map' })).toHaveAttribute(
      'aria-selected',
      'true',
    )
    await e.dansLaBoite('quel.ignorer').click()
    await expect(e.content('Château')).toHaveCount(0)
    await e.bouton('gauche.reglages').click()
    await e.dansLaBoite('reglages.remettre_dossier', { dossier: 'D:\\contents\\Château' }).click()
    await e.page.keyboard.press('Escape')
    await expect(e.content('Château')).toHaveAccessibleName(/Un dossier à reconnaître/)
    await e.verifierDeNouveau()
    await expect.poll(async () => (await e.appels('verifier')).length).toBe(2)
    await expect(e.content('Château')).toBeVisible()
    const envoyes = (await e.appels('enregistrerLiens')).map(([liens]) => liens)
    expect(envoyes).toEqual([
      [expect.objectContaining({ id: null, ignore: true })],
      [expect.objectContaining({ id: null, ignore: false })],
    ])
  })

  test('un dossier retiré se remet à sa place', async ({ e }) => {
    await e.ouvrir('jour')
    await e.bouton('gauche.reglages').click()
    await e.choisira('D:\\autres')
    await e.dansLaBoite('reglages.ajouter_dossier').click()
    const autres = e.dansLaBoite('reglages.retirer_dossier', { dossier: 'D:\\autres' })
    await expect(autres).toBeVisible()
    await e.dansLaBoite('reglages.retirer_dossier', { dossier: 'D:\\contents' }).click()
    await expect(e.boite.getByText("Retiré de la liste. Rien n'est effacé.")).toBeVisible()
    await e.dansLaBoite('reglages.remettre_dossier', { dossier: 'D:\\contents' }).click()
    await expect(e.boite.getByText("Retiré de la liste. Rien n'est effacé.")).toHaveCount(0)
    await expect
      .poll(async () => (await e.appels('ecrireReglages')).at(-1)?.[0])
      .toMatchObject({
        dossiers: ['D:\\contents', 'D:\\autres'],
      })
    await autres.click()
    await e.page.keyboard.press('Escape')
    await e.bouton('gauche.reglages').click()
    await expect(e.boite.getByText("Retiré de la liste. Rien n'est effacé.")).toHaveCount(0)
  })

  test('un réglage changé pendant une relecture le reste', async ({ e }) => {
    await e.ouvrir('lent-ouvert', 2)
    await expect(e.bouton('gauche.verifier')).not.toHaveAttribute('aria-busy', { timeout: 20_000 })
    const lectures = async () => (await e.appels('lireReglages')).length
    const avant = await lectures()
    await e.bouton('gauche.verifier').click()
    await e.bouton('gauche.reglages').click()
    const dx80 = e.boite.getByRole('checkbox', { name: e.dit('reglages.dx80') })
    await expect.poll(lectures, { timeout: 15_000, intervals: [50] }).toBeGreaterThan(avant)
    await dx80.check()
    await e.page.waitForTimeout(4000)
    await expect(dx80).toBeChecked()
  })
})
