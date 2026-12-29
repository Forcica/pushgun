import { expect, test } from './base.ts'

test.describe('télécharger', () => {
  test('la version d’un collègue arrive dans le dossier', async ({ e }) => {
    await e.ouvrir('jour')
    await e.content('Sons').click()
    await expect(e.etat).toHaveText('Léo a publié une nouvelle version.')
    await expect(e.page.getByText('Ajoute 6 sons de pluie.')).toBeVisible()
    await expect(e.page.getByText(e.dit('agir.anciens_gardes', { jours: 30 }))).toHaveCount(0)
    await expect(e.fichiers.locator('[data-coche]')).toHaveCount(0)
    await e.bouton('agir.telecharger', { n: 6 }).click()
    await expect(e.etat).toHaveText("À jour, téléchargé à l'instant.")
  })

  test('sans la liste des fichiers, la page Workshop se montre en entier', async ({ e }) => {
    await e.ouvrir('etats')
    await e.aller('Navires')
    await expect(e.bouton('agir.telecharger_version')).toBeEnabled()
    const abonnes = e.page.getByRole('listitem').filter({ hasText: e.dit('page.abonnes') })
    await expect(abonnes).toContainText(/1.284/)
  })

  test('aussi quand leur nombre est connu', async ({ e }) => {
    await e.ouvrir('nombre-connu')
    await e.aller('Navires')
    await expect(e.bouton('agir.telecharger', { n: 3 })).toBeEnabled()
    const abonnes = e.page.getByRole('listitem').filter({ hasText: e.dit('page.abonnes') })
    await expect(abonnes).toContainText(/1.284/)
  })

  test('un Content pas sur ce PC se range où l’on veut', async ({ e }) => {
    await e.ouvrir('jour')
    await e.aller('Ancienne map')
    await e.choisira('E:\\jeux')
    await e.bouton('agir.telecharger_dans').click()
    await expect(e.etat).toHaveText("À jour, téléchargé à l'instant.")
    expect((await e.appel('telechargerDans'))[1]).toBe('E:\\jeux\\Ancienne map')
  })

  test('« J’ai déjà son dossier » le relie sans rien télécharger', async ({ e }) => {
    await e.ouvrir('jour')
    await e.aller('Ancienne map')
    await e.choisira('D:\\perdu')
    await e.bouton('agir.deja_son_dossier').click()
    await expect(e.titre).toHaveText('perdu')
    await e.page.keyboard.press('Control+f')
    await e.page.keyboard.press('Escape')
    await expect(e.content('perdu')).toHaveAccessibleName(/À jour/)
    const [liens] = (await e.appel('enregistrerLiens')) as [{ dossier: string; id: string }[]]
    expect(liens).toEqual([
      expect.objectContaining({ dossier: 'D:\\perdu', id: expect.any(String) }),
    ])
    expect(await e.appels('recuperer')).toHaveLength(0)
  })

  test('un dossier introuvable se montre de nouveau', async ({ e }) => {
    await e.ouvrir('etats')
    await e.aller('Cuisine')
    await expect(e.bouton('entete.dossier')).toHaveCount(0)
    await e.choisira('E:\\contents\\cuisine')
    await e.bouton('agir.choisir_dossier').click()
    await expect(e.content('cuisine')).toHaveAccessibleName(/À jour/)
  })

  test('un dossier vide se change, même si l’ancien est toujours là', async ({ e }) => {
    await e.ouvrir('etats')
    await e.aller('Salon')
    await e.choisira('E:\\contents\\salon neuf')
    await e.bouton('agir.choisir_dossier').click()
    await expect(e.titre).toHaveText('salon neuf')
    const [liens] = (await e.appel('enregistrerLiens')) as [
      { dossier: string; id: string | null }[],
    ]
    expect(liens.map((l) => l.id === null)).toEqual([true, false])
    expect(liens[0]!.dossier).not.toBe(liens[1]!.dossier)
    expect(liens[1]!.dossier).toBe('E:\\contents\\salon neuf')
  })

  test('parmi plusieurs dossiers, l’outil prend celui de ce Content', async ({ e }) => {
    await e.ouvrir('jour')
    await e.aller('Ancienne map')
    await e.choisira('D:\\autres')
    await e.bouton('agir.deja_son_dossier').click()
    await expect.poll(async () => (await e.appels('enregistrerLiens')).length).toBe(1)
    const [liens] = (await e.appel('enregistrerLiens')) as [{ dossier: string; id: string }[]]
    expect(liens).toHaveLength(1)
    expect(liens[0]!.dossier).toMatch(/^D:\\autres\\/)
  })

  test('jamais comparé : l’outil lit d’abord la version en ligne', async ({ e }) => {
    await e.ouvrir('etats')
    await e.aller('Lampes')
    await e.bouton('agir.verifier').click()
    await expect(e.content('Lampes')).toHaveAccessibleName(/À jour/)
    await expect.poll(() => e.appels('comparer')).toHaveLength(1)
  })

  test('plusieurs fichiers changés par l’autre sont comptés', async ({ e }) => {
    await e.ouvrir('choix')
    await e.content('Map rp_harbor').click()
    await e.bouton('choix.tous_les_miens').click()
    await expect(
      e.page.getByText(
        'Étape 1 sur 2. Léo a aussi changé rp_harbor.bsp. Tes fichiers restent sur ton PC.',
      ),
    ).toBeVisible()
    await expect(e.geste).toHaveText('Télécharger rp_harbor.bsp')
  })
})

test.describe('pas sur ce PC', () => {
  test('sans dossier, l’écran montre ce qui est en ligne', async ({ e }) => {
    await e.ouvrir('premier')
    await expect(e.page.getByText(e.dit('gauche.content'))).toBeVisible()
    await e.bouton('premier.sans_dossier').click()
    await expect(e.content('Armes')).toHaveAccessibleName(/Pas sur ce PC/)
    await expect(e.bouton('agir.telecharger_dans')).toBeVisible()
    await e.page.reload()
    await expect(e.titre).not.toHaveText('Commence ici')
  })

  test('le dossier qui sera créé est annoncé', async ({ e }) => {
    await e.ouvrir('jour')
    await e.aller('Ancienne map')
    await expect(e.page.getByText(/^Un dossier «.Ancienne map.» sera créé/)).toBeVisible()
    await e.plus('prendre')
    await e.boite.getByRole('option', { name: 'Essai de map' }).click()
    await expect(e.boite.getByText(/^Un dossier «.Essai de map.» sera créé/)).toBeVisible()
  })
})

test.describe('les anciens fichiers', () => {
  test('les anciens fichiers s’ouvrent, avant et après un remplacement', async ({ e }) => {
    await e.ouvrir('jour')
    await e.content('Map rp_harbor').click()
    await e.bouton('agir.voir_anciens').click()
    await e.bouton('choix.garder_celle_de', { auteur: 'Léo' }).click()
    await e.bouton('agir.telecharger', { n: 2 }).click()
    await expect(e.page.getByRole('heading', { name: e.dit('repos.telecharge') })).toBeVisible()
    await e.bouton('agir.voir_anciens').click()
    await e.onglet('historique').click()
    await e.bouton('historique.anciens').click()
    await expect.poll(() => e.appels('ouvrirSauvegardes')).toHaveLength(3)
  })

  test('sans fichier remplacé, personne ne parle des anciens', async ({ e }) => {
    await e.ouvrir('jour')
    await e.content('Sons').click()
    await e.bouton('agir.telecharger', { n: 6 }).click()
    await expect(e.page.getByRole('heading', { name: e.dit('repos.telecharge') })).toBeVisible()
    await expect(e.page.getByText(/anciens fichiers/)).toHaveCount(0)
    await e.aller('Ancienne map')
    await e.bouton('agir.telecharger_dans').click()
    await expect(e.etat).toHaveText("À jour, téléchargé à l'instant.")
    await expect(e.page.getByText(/anciens fichiers/)).toHaveCount(0)
  })
})
