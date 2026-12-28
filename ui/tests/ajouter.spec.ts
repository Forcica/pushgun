import { expect, test } from './base.ts'

test.describe('ajouter', () => {
  test('un dossier jamais publié', async ({ e }) => {
    await e.ouvrir('jour')
    await e.plus('nouveau')
    await e.choisira('D:\\contents\\Château')
    await e.dansLaBoite('commun.parcourir').click()
    await expect(e.boite.getByLabel(e.dit('ajouter.titre_du_content'))).toHaveValue('Château')
    await expect(e.boite.getByText(/240.textures, 96.modèles et 82.sons/)).toBeVisible()
    await e.dansLaBoite('ajouter.choisir_image').click()
    await expect(e.boite.getByText('foret.png')).toBeVisible()
    await e.dansLaBoite('ajouter.publier').click()
    await expect(e.boite).toHaveCount(0)
    await expect(e.titre).toHaveText('Château')
    await expect(e.etat).toHaveText("Publié à l'instant.")
    expect((await e.appel('creerContent'))[0]).toMatchObject({
      dossier: 'D:\\contents\\Château',
      visibilite: 'non_liste',
      image: 'C:\\images\\foret.png',
    })
  })

  test('un refus de Steam dit ce qu’est devenue la page, et garde la saisie', async ({ e }) => {
    await e.ouvrir('jour')
    await e.plus('nouveau')
    await e.boite
      .getByLabel(e.dit('ajouter.dossier'), { exact: true })
      .fill('D:\\contents\\Château')
    await e.page.keyboard.press('Tab')
    const titre = e.boite.getByLabel(e.dit('ajouter.titre_du_content'))
    await titre.fill('refus')
    await e.dansLaBoite('ajouter.publier').click()
    await expect(e.boite.getByRole('alert')).toContainText('Sa page existe déjà, vide')
    await expect(titre).toHaveValue('refus')
  })

  test('un dossier qui en contient plusieurs', async ({ e }) => {
    await e.ouvrir('jour')
    await e.plus('nouveau')
    await e.choisira('D:\\autres')
    await e.dansLaBoite('commun.parcourir').click()
    await e.dansLaBoite('ajouter.ajouter', { n: 3 }).click()
    await expect(e.content('Tour')).toBeVisible()
    await e.deplier()
    await expect(e.content('carte')).toHaveAccessibleName(/À jour/)
    expect((await e.appel('ecrireReglages'))[0]).toMatchObject({
      dossiers: ['D:\\contents', 'D:\\autres'],
    })
  })

  test('un dossier sans Content le dit', async ({ e }) => {
    await e.ouvrir('jour')
    await e.plus('nouveau')
    await e.choisira('D:\\vide')
    await e.dansLaBoite('commun.parcourir').click()
    await expect(e.boite.getByRole('alert')).toBeVisible()
    await expect(e.dansLaBoite('ajouter.publier')).toBeDisabled()
  })

  test('un dossier non reconnu trouve son Content en ligne', async ({ e }) => {
    await e.ouvrir('etats')
    await e.aller('Château')
    await expect(e.etat).toHaveText('À quel Content en ligne correspond ce dossier ?')
    await e.page.locator('[data-principal]').click()
    await expect(e.dansLaBoite('quel.choisir')).toBeDisabled()
    await e.boite.getByRole('option', { name: 'Essai de map' }).click()
    await e.dansLaBoite('quel.choisir').click()
    await expect(e.boite).toHaveCount(0)
    await expect(e.etat).not.toHaveText('À quel Content en ligne correspond ce dossier ?')
    await expect(e.titre).toHaveText('Château')
    await expect(e.content('Château')).toHaveCount(1)
    await expect(e.content('Essai de map')).toHaveCount(0)
  })

  test('un lien douteux se corrige : l’ancien lien part d’abord', async ({ e }) => {
    await e.ouvrir('lien-douteux', 12)
    await e.bouton('agir.verifier').click()
    await e.bouton('agir.erreur_lien').click()
    await e.boite.getByRole('option', { name: 'Armes, version 2024' }).click()
    await e.dansLaBoite('quel.choisir').click()
    await expect(e.titre).toHaveText('Armes (Armes, version 2024)')
    await e.page.getByLabel(e.dit('gauche.rechercher_content')).fill('armes')
    await expect(e.content('Armes')).toHaveCount(1)
    const noms = await e.page.evaluate(() =>
      (window as unknown as { essai: { appels: { nom: string }[] } }).essai.appels.map(
        (a) => a.nom,
      ),
    )
    expect(noms.indexOf('retirerLien')).toBeGreaterThan(0)
    expect(noms.indexOf('retirerLien')).toBeLessThan(noms.lastIndexOf('enregistrerLiens'))
  })

  test('« + » propose de publier, ou de télécharger', async ({ e }) => {
    const { page } = e
    await e.ouvrir('jour')
    const plus = e.bouton('gauche.ajouter')
    await plus.focus()
    await page.keyboard.press('Enter')
    await expect(page.getByRole('menuitem')).toHaveCount(2)
    await expect(page.getByRole('menuitem').first()).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('menu')).toBeHidden()
    await expect(plus).toBeFocused()
    await page.keyboard.press('Enter')
    await page.keyboard.press('ArrowDown')
    await page.keyboard.press('Enter')
    await expect(e.boite.getByRole('heading')).toHaveText('Télécharger un Content en ligne')
    await expect(e.dansLaBoite('agir.telecharger_dans')).toBeDisabled()
    await e.boite.getByRole('option', { name: 'Ancienne map' }).click()
    await e.choisira('E:\\jeux')
    await e.dansLaBoite('agir.telecharger_dans').click()
    await expect(e.titre).toHaveText('Ancienne map')
    await expect(e.etat).toHaveText("À jour, téléchargé à l'instant.")
    expect((await e.appel('telechargerDans'))[1]).toBe('E:\\jeux\\Ancienne map')
  })

  test('l’image choisie se montre tout de suite, un refus le dit', async ({ e }) => {
    await e.ouvrir('jour')
    await e.onglet('fiche').click()
    const vignette = e.page.locator('.fiche img')
    const avant = await vignette.getAttribute('src')
    await e.prendraImage('C:\\images\\croquis.psd')
    await e.bouton('fiche.changer_image').click()
    await expect(e.page.getByRole('alert')).toBeVisible()
    await expect(e.page.locator('[data-principal]')).toBeDisabled()
    await e.prendraImage('C:\\images\\foret.png')
    await e.bouton('fiche.changer_image').click()
    await expect(vignette).not.toHaveAttribute('src', avant!)
    expect(await e.appels('modifierFiche')).toHaveLength(0)
    await e.page.locator('[data-principal]').click()
    await expect(e.page.getByText('Enregistré sur le Workshop.')).toBeVisible()

    await e.plus('nouveau')
    await e.choisira('D:\\contents\\Château')
    await e.dansLaBoite('commun.parcourir').click()
    await e.dansLaBoite('ajouter.choisir_image').click()
    await expect(e.boite.locator('img')).toBeVisible()
  })
})

test.describe('premier lancement', () => {
  test('un seul bouton, puis ce que l’outil a reconnu', async ({ e }) => {
    await e.ouvrir('premier')
    await expect(e.titre).toHaveText('Commence ici')
    await expect(e.page.locator('.plein')).toHaveCount(1)
    await e.bouton('premier.choisir').click()
    await expect(e.titre).toHaveText('Map rp_harbor')
    await expect(e.content('Sons')).toHaveAccessibleName(/6 fichiers à télécharger/)
    await expect(e.content('Château')).toHaveAccessibleName(/Un dossier à reconnaître/)
  })

  test('le dossier de gmpublisher est proposé', async ({ e }) => {
    await e.ouvrir('premier-connu')
    await expect(e.page.getByText(/gmpublisher utilise ce dossier.: D:\\contents/)).toBeVisible()
    await e.bouton('premier.utiliser', { n: 1 }).click()
    await expect(e.titre).toHaveText('Map rp_harbor')
  })

  test('sans Steam, on ouvre Steam d’abord', async ({ e }) => {
    await e.ouvrir('premier-sans-steam')
    await e.bouton('bande.ouvrir_steam').click()
    await expect(e.titre).toHaveText('Commence ici')
  })

  test('sans rien en ligne, il dit comment commencer', async ({ e }) => {
    await e.ouvrir('premier-rien')
    await e.bouton('premier.sans_dossier').click()
    await expect(e.titre).toHaveText('Publie ton premier Content')
    await expect(e.page.locator('.plein')).toHaveCount(1)
    await e.page.locator('[data-principal]').click()
    await expect(e.boite.getByLabel(e.dit('ajouter.dossier'), { exact: true })).toBeVisible()
  })

  test('un compte vide le dit, et dit quoi faire', async ({ e }) => {
    await e.ouvrir('premier-rien')
    await e.plus('prendre')
    await expect(e.boite.getByText('Aucun Content en ligne sur ton compte.')).toBeVisible()
    await expect(e.boite.getByText(/ajouter comme contributeur/)).toBeVisible()
    await e.page.keyboard.press('Escape')
    await e.bouton('premier.choisir').click()
    await expect(e.titre).toHaveText('Château')
    await e.principal.click()
    await expect(e.boite.getByText('Aucun Content en ligne sur ton compte.')).toBeVisible()
  })
})

test.describe('relier un dossier', () => {
  test('lier un dossier ne dit jamais « à jour » avant la comparaison', async ({ e }) => {
    await e.ouvrir('etats', 2)
    await e.aller('Château')
    await e.page.evaluate(() => {
      const dits: string[] = []
      Object.assign(window, { dits })
      const noter = () => dits.push(document.querySelector('main')!.textContent!)
      new MutationObserver(noter).observe(document.body, {
        subtree: true,
        childList: true,
        characterData: true,
      })
    })
    await e.bouton('agir.deja_en_ligne').click()
    await e.boite.getByRole('option', { name: 'Essai de map' }).click()
    await e.dansLaBoite('quel.choisir').click()
    await expect(e.titre).toHaveText('Château')
    await expect(e.etat).toHaveText('Ton dossier et la version en ligne sont différents.')
    expect(await e.appels('comparer')).toHaveLength(0)
    const dits = await e.page.evaluate(() => (window as unknown as { dits: string[] }).dits)
    expect(dits.length).toBeGreaterThan(3)
    expect(dits.some((x) => x.includes("Ce Content n'a pas encore été vérifié."))).toBe(true)
    expect(dits.filter((x) => /identique|Aucun changement/.test(x))).toEqual([])
  })

  test('s’il faut télécharger pour comparer, un clic est demandé', async ({ e }) => {
    await e.ouvrir('etats')
    await e.aller('Château')
    await e.bouton('agir.deja_en_ligne').click()
    await e.boite.getByRole('option', { name: 'Armes, version 2024' }).click()
    await e.dansLaBoite('quel.choisir').click()
    await expect(e.page.getByText(/800.Mo à télécharger/)).toBeVisible()
    await expect(e.content('Château')).toHaveAccessibleName(/Pas encore vérifié/)
    await e.bouton('agir.verifier').click()
    await expect(e.etat).toHaveText('Ton dossier et la version en ligne sont différents.')
  })
})
