import { expect, test } from './base.ts'
import type { Ecran } from './outils.ts'

test.describe('choisir', () => {
  test('une texture changée des deux côtés', async ({ e }) => {
    await e.ouvrir('jour')
    await e.content('Map rp_harbor').click()
    await expect(e.etat).toHaveText('Léo et toi avez changé la même texture.')
    const bouton = e.page.locator('[data-principal]')
    await expect(bouton).toHaveText('Choisis une texture')
    await expect(bouton).toBeDisabled()
    await e.bouton('choix.garder_celle_de', { auteur: 'Léo' }).click()
    await expect(e.geste).toHaveText(/^Télécharger 2.fichiers$/)
    await e.bouton('choix.garder_la_mienne').click()
    await expect(e.geste).toHaveText('Télécharger rp_harbor.bsp')
    await bouton.click()
    await expect(e.content('Map rp_harbor')).toHaveAccessibleName(/1 fichier à publier/)
    expect((await e.appel('resoudre'))[1]).toEqual([
      { chemin: 'materials/rp_harbor/affiche.vtf', garder: 'mien' },
    ])
  })

  test('d’un coup pour ce qui reste, un modèle en entier', async ({ e }) => {
    await e.ouvrir('choix')
    await e.content('Map rp_harbor').click()
    const bouton = e.page.locator('[data-principal]')
    await expect(e.page.getByText(/^5.choix à faire$/)).toBeVisible()
    await expect(e.content('Map rp_harbor')).toHaveAccessibleName(/5.choix à faire/)
    await expect(bouton).toHaveText('Choisis une version')
    await e.fichier('phare').click()
    await e.bouton('choix.garder_celle_de', { auteur: 'Léo' }).click()
    await e.bouton('choix.tous_les_miens').click()
    await expect(bouton).toBeEnabled()
    await bouton.click()
    await expect.poll(async () => (await e.appels('resoudre')).length).toBe(1)
    const [[, choix]] = (await e.appels('resoudre')) as [
      [string, { chemin: string; garder: string }[]],
    ]
    expect(
      choix
        .filter((x) => x.garder === 'leur')
        .map((x) => x.chemin)
        .sort(),
    ).toEqual([
      'models/rp_harbor/phare.dx90.vtx',
      'models/rp_harbor/phare.mdl',
      'models/rp_harbor/phare.phy',
      'models/rp_harbor/phare.vvd',
    ])
    expect(choix.filter((x) => x.garder === 'mien')).toHaveLength(4)
  })

  for (const [scene, phrase] of [
    ['choix-ligne', /a changé en ligne. Choisis de nouveau/],
    ['choix-dossier', /a changé dans ton dossier. Choisis de nouveau/],
  ] as const)
    test(`${scene} : un choix dépassé s’efface, et l’écran le dit`, async ({ e }) => {
      await e.ouvrir(scene, 1.5)
      await e.content('Map rp_harbor').click()
      await e.bouton('choix.tous_les_miens').click()
      await expect(e.page.locator('[data-principal]')).toBeEnabled()
      await expect(e.page.getByRole('status').filter({ hasText: phrase })).toBeVisible()
      await expect(e.page.locator('[data-principal]')).toBeDisabled()
      expect(await e.appels('resoudre')).toHaveLength(0)
    })

  test('choix-muet : un changement que rien n’annonce est vu au moment de partir', async ({
    e,
  }) => {
    await e.ouvrir('choix-muet', 3)
    await e.content('Map rp_harbor').click()
    await e.bouton('choix.tous_les_miens').click()
    await e.page.waitForTimeout(1200)
    await e.page.locator('[data-principal]').click()
    await expect(e.page.getByText(/Choisis de nouveau/)).toBeVisible()
    expect(await e.appels('resoudre')).toHaveLength(0)
  })

  test('un échec garde les choix déjà faits', async ({ e }) => {
    await e.ouvrir('choix-rate', 12)
    await e.content('Map rp_harbor').click()
    await e.bouton('choix.tous_les_miens').click()
    await e.page.locator('[data-principal]').click()
    await expect(e.page.getByText("Un dossier porte le nom d'un fichier")).toBeVisible()
    await expect(e.page.getByText('sound/pluie/fine.wav')).toBeVisible()
  })
})

test.describe('première comparaison', () => {
  type Choix = { chemin: string; garder: string }[]

  const resolu = async (e: Ecran) => {
    await expect.poll(async () => (await e.appels('resoudre')).length).toBe(1)
    return (await e.appel('resoudre'))[1] as Choix
  }

  test('des fichiers plus récents : un clic les garde, un clic les publie', async ({ e }) => {
    await e.ouvrir('dates-recents')
    await expect(e.etat).toHaveText(e.dit('etat.premiere.plus_recents', { n: 20 }))
    await expect(e.content('Armes')).toHaveAccessibleName(/un choix à faire/i)
    await expect(e.page.getByText(/^20.choix à faire$/)).toHaveCount(0)
    await expect(e.geste).toHaveText(/^Garder mes 20.fichiers$/)
    await e.principal.click()
    const choix = await resolu(e)
    expect(choix).toHaveLength(20)
    expect(choix.every((x) => x.garder === 'mien')).toBe(true)
    await expect(e.page.getByText(e.dit('choix.etape_2'))).toBeVisible()
    await expect(e.geste).toHaveText(/^Publier 23.fichiers$/)
    await e.principal.click()
    await expect(e.etat).toHaveText("Publié à l'instant.")
  })

  test('garder ceux en ligne contre le conseil : deux clics, et le remplacement est dit', async ({
    e,
  }) => {
    await e.ouvrir('dates-recents')
    await e.bouton('choix.garder_les_leurs', { n: 20 }).click()
    await expect(e.geste).toHaveText(/^Télécharger 20.fichiers$/)
    await expect(e.page.getByText(/^Tes anciens fichiers sont gardés 30.jours\./)).toBeVisible()
    expect(await e.appels('resoudre')).toHaveLength(0)
    await e.principal.click()
    expect((await resolu(e)).every((x) => x.garder === 'leur')).toBe(true)
    await expect(e.geste).toHaveText(/^Publier 3.fichiers$/)
  })

  test('un fichier choisi à la main : le reste se choisit comme d’habitude', async ({ e }) => {
    await e.ouvrir('dates-recents')
    await e.fichier('lame_4.vtf').click()
    await e.bouton('choix.garder_en_ligne').click()
    await expect(e.page.getByText(/^Encore 19.choix$/)).toBeVisible()
    await e.bouton('choix.tous_les_miens').click()
    await expect(e.geste).toHaveText('Télécharger lame_4.vtf')
    await e.principal.click()
    const choix = await resolu(e)
    expect(choix.filter((x) => x.garder === 'leur')).toEqual([
      { chemin: 'materials/armes/lame_4.vtf', garder: 'leur' },
    ])
  })

  test('la version en ligne est plus récente : un clic la prend', async ({ e }) => {
    await e.ouvrir('dates-anciens')
    await expect(e.etat).toHaveText(e.dit('etat.premiere.plus_anciens', { n: 8 }))
    await expect(e.geste).toHaveText('Garder ceux en ligne')
    await e.principal.click()
    expect((await resolu(e)).every((x) => x.garder === 'leur')).toBe(true)
    await expect(e.etat).toHaveText(/^À jour/)
  })

  test('des fichiers seulement en ligne se téléchargent', async ({ e }) => {
    await e.ouvrir('dates-en-ligne')
    await expect(e.etat).toHaveText(e.dit('etat.premiere.seulement_en_ligne', { n: 2 }))
    await expect(e.geste).toHaveText(/^Télécharger 2.fichiers$/)
    await expect(e.bouton('choix.ne_pas_les_prendre', { n: 2 })).toBeVisible()
    await expect(e.page.locator('.droite img')).toHaveCount(1)
  })

  test('des conseils différents : le bouton suit chacun', async ({ e }) => {
    await e.ouvrir('dates-melange')
    await expect(e.geste).toHaveText('Garder les plus récents')
    await e.principal.click()
    const choix = await resolu(e)
    expect(choix.find((x) => x.chemin.endsWith('icone.vtf'))!.garder).toBe('leur')
    expect(choix.filter((x) => x.garder === 'mien')).toHaveLength(4)
  })

  for (const [scene, raison] of [
    ['dates-douteuses', 'dates_douteuses'],
    ['dates-partiel', 'melange'],
  ] as const)
    test(`${scene} : l’outil dit pourquoi il ne conseille rien`, async ({ e }) => {
      await e.ouvrir(scene)
      await expect(e.page.getByText(e.dit(`choix.raison.${raison}`))).toBeVisible()
      await expect(e.page.getByText(/^5.choix à faire$/)).toBeVisible()
      await expect(e.principal).toBeDisabled()
      await expect(e.page.locator('.plein:enabled')).toHaveCount(0)
    })

  test('que des ajouts : rien à choisir', async ({ e }) => {
    await e.ouvrir('dates-ajouts')
    await expect(e.content('Armes')).toHaveAccessibleName(/13 fichiers à publier/)
    await expect(e.geste).toHaveText(/^Publier 13.fichiers$/)
    await expect(e.principal).toBeEnabled()
  })

  test('un fichier qui n’est pas en ligne se voit en grand, et le garder vient d’abord', async ({
    e,
  }) => {
    await e.ouvrir('dates-partiel')
    await e.fichier('fourreau.vtf').click()
    await expect(e.page.locator('.droite img')).toHaveCount(1)
    await expect(e.page.getByText(e.dit('choix.pas_en_ligne'))).toBeVisible()
    const boutons = e.page.locator('.droite').getByRole('button')
    await expect(boutons).toHaveText(['Le garder', 'Le retirer de mon dossier'])
    await expect(boutons.last()).toBeInViewport()
  })

  test('le même jour des deux côtés : l’heure ; une petite texture : sa taille', async ({ e }) => {
    await e.ouvrir('dates-un')
    await expect(e.page.locator('.gestes p')).toHaveText([/^hier, 19:31/, /^hier, 20:28/])
    await expect(e.page.getByText('16 × 16')).toHaveCount(1)
    await expect(e.page.getByText(e.dit('choix.conseillee'))).toHaveCount(1)
  })
})

test.describe('deux versions', () => {
  test('garder la sienne : deux étapes, dites avant et après', async ({ e }) => {
    await e.ouvrir('jour')
    await e.content('Map rp_harbor').click()
    await e.bouton('choix.garder_la_mienne').click()
    await expect(
      e.page.getByText(
        'Étape 1 sur 2. Léo a aussi changé rp_harbor.bsp. Ta texture reste sur ton PC.',
      ),
    ).toBeVisible()
    await e.bouton('agir.telecharger_fichier', { fichier: 'rp_harbor.bsp' }).click()
    await expect(e.page.getByText(/^Étape 2 sur 2\./)).toBeVisible()
    await e.bouton('agir.publier', { n: 1 }).click()
    await expect(e.etat).toHaveText("Publié à l'instant.")
    await expect(e.page.getByText(/^Étape/)).toHaveCount(0)
  })

  test('prendre celle de l’autre : une seule étape, personne n’en parle', async ({ e }) => {
    await e.ouvrir('jour')
    await e.content('Map rp_harbor').click()
    await e.bouton('choix.garder_celle_de', { auteur: 'Léo' }).click()
    await expect(e.bouton('agir.telecharger', { n: 2 })).toBeEnabled()
    await expect(e.page.getByText(/^Étape/)).toHaveCount(0)
  })

  for (const [quoi, scene, content, fichier, enLigne, mien] of [
    ['texture à publier', 'jour', 'Armes', 'lames.vtf', 'En ligne', 'Ta version'],
    ['matériau à publier', 'jour', 'Armes', 'claymore.vmt', 'En ligne', 'Ta version'],
    ['modèle à publier', 'etats', 'Gares', 'quai', 'En ligne', 'Ta version'],
    ['map à télécharger', 'jour', 'Map rp_harbor', 'affiche', 'Celle de Léo', 'La tienne'],
    ['matériau à choisir', 'choix', 'Map rp_harbor', 'eau.vmt', 'Celle de Léo', 'La tienne'],
    ['modèle à choisir', 'choix', 'Map rp_harbor', 'phare', 'Celle de Léo', 'La tienne'],
    ['texture conseillée', 'dates-recents', 'Armes', 'lame_2.vtf', 'Celle en ligne', 'La tienne'],
  ] as const)
    test(`en ligne à gauche, le sien à droite : ${quoi}`, async ({ e }) => {
      await e.ouvrir(scene)
      await e.aller(content)
      await e.fichier(fichier).first().click()
      const place = (nom: string) =>
        e.page
          .locator('.droite')
          .getByText(new RegExp(`^[−+]?${nom}$`))
          .first()
          .boundingBox()
      const [gauche, droite] = [await place(enLigne), await place(mien)]
      expect(gauche!.x + gauche!.width).toBeLessThan(droite!.x)
      expect(Math.abs(gauche!.y - droite!.y)).toBeLessThan(2)
    })

  for (const [scene, content, fichier, noms] of [
    ['etats', 'Gares', 'annonce', ['En ligne', 'Ta version']],
    ['choix', 'Map rp_harbor', 'vagues', ['Celle de Léo', 'La tienne']],
  ] as const)
    test(`deux sons : celui en ligne au-dessus, ${scene}`, async ({ e }) => {
      await e.ouvrir(scene)
      await e.aller(content)
      await e.fichier(fichier).click()
      await expect(e.page.locator('.droite section b')).toHaveText([...noms])
    })
})
