import { expect, test } from './base.ts'

test.describe('publier', () => {
  test('la note est proposée, on la change, tout part', async ({ e }) => {
    await e.ouvrir('jour')
    await expect(e.note).toHaveValue('Ajoute la claymore et ses sons. Refait les lames.')
    await e.note.fill('Lames neuves.')
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect(e.page.getByRole('progressbar')).toBeVisible()
    await expect(e.etat).toHaveText(e.dit('etat.en_cours'))
    await expect(e.etat).toHaveText("Publié à l'instant.")
    await expect(e.titre).toHaveText('Armes')
    await expect(
      e.page.getByRole('heading', { name: e.dit('repos.publies', { n: 9 }) }),
    ).toBeVisible()
    const [demandes] = (await e.appel('publier')) as [object[]]
    expect(demandes).toEqual([
      expect.objectContaining({ chemins: null, note: 'Lames neuves.', discord: false }),
    ])
    await e.onglet('historique').click()
    await expect(
      e.page
        .getByRole('listbox', { name: e.dit('historique.versions') })
        .getByRole('option')
        .first(),
    ).toContainText('Lames neuves.')
  })

  test('seuls les fichiers cochés partent', async ({ e }) => {
    await e.ouvrir('jour')
    await e.fichier('lames.vtf').locator('[data-coche]').click()
    await expect(e.bouton('agir.publier', { n: 8 })).toBeEnabled()
    for (const son of ['parade_1', 'parade_2']) await e.fichier(son).locator('[data-coche]').click()
    await expect(e.bouton('agir.publier', { n: 6 })).toBeEnabled()
    await e.fichier('.mdl').locator('[data-coche]').click()
    await expect(e.bouton('agir.publier', { n: 2 })).toBeEnabled()
    for (const nom of ['claymore.vtf', 'claymore.vmt'])
      await e.fichier(nom).locator('[data-coche]').click()
    await expect(e.bouton('agir.cocher')).toBeDisabled()
  })

  test('un fichier supprimé est décoché : le cocher le retire du Workshop', async ({ e }) => {
    await e.ouvrir('jour')
    await e.content('Véhicules').click()
    await expect(e.fichier('ancien')).toHaveAttribute('aria-checked', 'false')
    await expect(e.bouton('agir.publier', { n: 1 })).toBeEnabled()
    await e.fichier('ancien').locator('[data-coche]').click()
    await expect(e.bouton('agir.publier', { n: 5 })).toBeEnabled()
  })

  test('ou bien on le laisse en ligne, et il n’en est plus question', async ({ e }) => {
    await e.ouvrir('etats')
    await e.aller('Tentes')
    await e.fichier('corde.vtf').click()
    await expect(e.page.getByText(e.dit('apercu.fichier_exclu_a_retirer'))).toBeVisible()
    await e.fichier('toile.vtf').click()
    await expect(e.page.getByText(e.dit('apercu.fichier_a_retirer'))).toBeVisible()
    await e.bouton('agir.laisser_en_ligne', { n: 2 }).click()
    await expect(e.bouton('agir.laisser_en_ligne', { n: 2 })).toHaveCount(0)
    await expect(e.content('Tentes')).toContainText('1')
    expect((await e.appel('cocher')).slice(1)).toEqual([
      ['materials/tentes/toile.vtf', 'materials/tentes/corde.vtf'],
      false,
    ])
  })

  test('plusieurs Contents d’un coup, chacun avec sa note', async ({ e }) => {
    await e.ouvrir('jour')
    await e.tout.click()
    await expect(e.boite.getByRole('checkbox')).toHaveCount(3)
    await e.boite.getByRole('checkbox', { name: 'Véhicules' }).uncheck()
    await e.boite.getByLabel(e.dit('tout.note_pour', { nom: 'Armes' })).fill('Tout neuf.')
    await e.dansLaBoite('tout.lancer').click()
    await expect(e.boite).toHaveCount(0)
    await e.deplier()
    await expect(e.content('Sons')).toHaveAccessibleName(/À jour/)
    await expect(e.content('Armes')).toHaveAccessibleName(/À jour/)
    await expect(e.content('Véhicules')).toHaveAccessibleName(/5 fichiers à publier/)
    expect((await e.appel('publier'))[0]).toEqual([expect.objectContaining({ note: 'Tout neuf.' })])
    expect(((await e.appel('recuperer'))[0] as string[]).length).toBe(1)
  })

  test('un double clic ne publie qu’une fois', async ({ e }) => {
    await e.ouvrir('jour')
    await e.bouton('agir.publier', { n: 9 }).dblclick()
    await expect(e.etat).toHaveText("Publié à l'instant.")
    await expect.poll(() => e.appels('publier')).toHaveLength(1)
    expect(await e.appels('annulerTache')).toHaveLength(0)
  })

  test('un échec dit pourquoi, et « Réessayer » garde la note', async ({ e }) => {
    await e.ouvrir('echec', 12)
    await e.note.fill('Deuxième essai.')
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect(e.page.getByText("Steam n'a pas répondu à temps")).toBeVisible()
    await e.bouton('agir.reessayer').click()
    await expect(e.etat).toHaveText("Publié à l'instant.")
    const notes = (await e.appels('publier')).map(([d]) => (d as { note: string }[])[0]!.note)
    expect(notes).toEqual(['Deuxième essai.', 'Deuxième essai.'])
  })

  test('envoyé mais pas encore visible : ni succès, ni échec, ni bouton', async ({ e }) => {
    await e.ouvrir('suspens', 12)
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect(e.etat).toHaveText('Envoyé. Steam ne le montre pas encore.')
    await expect(e.page.locator('[data-principal]')).toHaveCount(0)
    await expect(e.content('Armes')).toHaveAccessibleName(/Envoyé/)
  })

  test('quelqu’un a publié avant : on télécharge d’abord, puis on publie', async ({ e }) => {
    await e.ouvrir('croise', 12)
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect(e.page.getByText('Léo a publié la version 4 avant toi')).toBeVisible()
    await e.bouton('agir.telecharger_fichier', { fichier: 'fourreau.vtf' }).click()
    await expect(e.bouton('agir.publier', { n: 9 })).toBeEnabled()
  })

  test('trop gros, ou pas son Content : le bouton ne ment pas', async ({ e }) => {
    await e.ouvrir('etats')
    await e.aller('Ponts')
    await expect(e.bouton('agir.publier', { n: 1 })).toBeDisabled()
    await expect(e.page.getByRole('alert')).toContainText(/4,12.Go.*120.Mo/)
    await e.aller('Statues')
    await expect(e.page.locator('[data-principal]')).toHaveCount(0)
    await expect(e.page.getByText(e.dit('agir.pas_ton_content'))).toBeVisible()
  })

  test('l’annonce Discord ratée se renvoie', async ({ e }) => {
    await e.ouvrir('discord', 12)
    await e.bouton('agir.publier', { n: 9 }).click()
    await e.bouton('agir.renvoyer_annonce').click()
    await expect(e.bouton('agir.renvoyer_annonce')).toHaveCount(0)
    expect((await e.appel('publier'))[0]).toEqual([expect.objectContaining({ discord: true })])
  })

  test('un échec ne dit pas que le Content n’est plus en ligne', async ({ e }) => {
    await e.ouvrir('echec', 12)
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect(e.page.getByRole('alert')).toContainText("L'ancienne est toujours en ligne.")
    await expect(e.page.getByRole('alert')).not.toContainText("n'est pas en ligne")
  })
})

test.describe('après l’envoi', () => {
  test('après une publication partielle, l’écran dit les deux', async ({ e }) => {
    await e.ouvrir('jour')
    for (const nom of ['parade_1', 'parade_2']) await e.fichier(nom).locator('[data-coche]').click()
    await e.fichier('parade_2').click()
    await e.bouton('agir.publier', { n: 7 }).click()
    await expect(e.etat).toHaveText(/^À jour, sauf 2.fichiers non cochés\.$/)
    await expect(
      e.page.getByRole('heading', { name: e.dit('repos.publies', { n: 7 }) }),
    ).toBeVisible()
    const bouton = e.bouton('agir.cocher')
    await expect(bouton).toBeDisabled()
    const avant = await bouton.boundingBox()
    await e.fichier('parade_1').locator('[data-coche]').click()
    const publier = e.bouton('agir.publier', { n: 1 })
    await expect(publier).toBeEnabled()
    expect((await publier.boundingBox())!.y).toBe(avant!.y)
    await e.fichier('parade_2').click()
    await expect(e.bouton('apercu.ecouter')).toBeVisible()
  })

  test('des fichiers retirés du Workshop ne sont pas « en ligne »', async ({ e }) => {
    await e.ouvrir('jour')
    await e.content('Véhicules').click()
    await e.bouton('agir.publier', { n: 1 }).click()
    await expect(
      e.page.getByRole('heading', { name: e.dit('repos.publies', { n: 1 }) }),
    ).toBeVisible()
    await expect(e.page.locator('main')).not.toContainText('identique')
    await e.fichier('ancien').locator('[data-coche]').click()
    await e.bouton('agir.publier', { n: 4 }).click()
    await expect(
      e.page.getByRole('heading', { name: e.dit('repos.publies_avec_retraits', { n: 4 }) }),
    ).toBeVisible()
  })

  test('l’historique compte ce qui est parti', async ({ e }) => {
    await e.ouvrir('jour')
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect(e.etat).toHaveText("Publié à l'instant.")
    await e.onglet('historique').click()
    const ligne = (cle: string) =>
      e.page
        .getByRole('listitem')
        .filter({ hasText: e.dit(cle) })
        .locator('.doux')
    await expect(ligne('historique.ajoutes')).toHaveText('7')
    await expect(ligne('historique.modifies')).toHaveText('2')
  })

  test('le même compte partout, puis ce qui reste', async ({ e }) => {
    await e.ouvrir('choix')
    await e.content('Map rp_harbor').click()
    await e.bouton('choix.garder_la_mienne').click()
    await expect(e.page.getByText(/^Encore 4.choix$/)).toBeVisible()
    await expect(e.content('Map rp_harbor')).toHaveAccessibleName(/Encore 4.choix/)
    await e.bouton('choix.tous_en_ligne').click()
    await expect(e.content('Map rp_harbor')).toHaveAccessibleName(/prêt à télécharger/)
  })
})

test.describe('les signes', () => {
  test('trois signes : un choix, un dossier inconnu, un échec', async ({ e }) => {
    await e.ouvrir('etats')
    const signe = (nom: string) => e.content(nom).locator('.etat')
    const vus = await Promise.all(
      ['Map rp_harbor', 'Château', 'Cuisine'].map(async (nom) => {
        const [dessin, couleur] = await signe(nom).evaluate((n) => [
          n.querySelector('path')!.getAttribute('d')!,
          getComputedStyle(n).color,
        ])
        return { dessin, couleur }
      }),
    )
    expect(new Set(vus.map((v) => v.dessin)).size).toBe(3)
    expect(new Set(vus.map((v) => v.couleur)).size).toBe(3)
    await signe('Château').hover()
    await expect(e.page.getByRole('tooltip')).toHaveText('Un dossier à reconnaître')
  })

  test('l’état d’un fichier est écrit en toutes lettres', async ({ e }) => {
    await e.ouvrir('jour')
    await expect(e.fichier('claymore.vtf')).toContainText('Ajouté')
    await expect(e.fichier('lames.vtf')).toContainText('Modifié')
    await e.content('Véhicules').click()
    await expect(e.fichier('ancien')).toContainText('Retiré')
    await e.content('Map rp_harbor').click()
    await expect(e.fichier('affiche')).toContainText('À choisir')
  })
})

test.describe('plusieurs à la fois', () => {
  test('« Tout mettre à jour » dit ce qui manque, et pourquoi', async ({ e }) => {
    await e.ouvrir('jour')
    const tout = e.tout
    await tout.hover()
    await expect(e.page.getByRole('tooltip')).toHaveText(e.dit('gauche.tout_aide'))
    await tout.click()
    await expect(e.boite.getByText('Map rp_harbor attend ton choix.')).toBeInViewport()
  })

  test('le bouton du bas dit ce qu’il fait, la boîte aussi', async ({ e }) => {
    await e.ouvrir('jour')
    await expect(e.tout).toHaveText(/^Publier et télécharger \(3\)$/)
    await e.tout.click()
    await expect(e.boite.getByRole('heading')).toHaveText(/^Publier et télécharger \(3\)$/)
    await e.page.keyboard.press('Escape')
    await e.content('Sons').click()
    await e.bouton('agir.telecharger', { n: 6 }).click()
    await expect(e.tout).toHaveText(/^Tout publier \(2\)$/)
  })
})
