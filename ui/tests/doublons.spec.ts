import { expect, test } from './base.ts'
import type { Ecran } from './outils.ts'

const champ = (e: Ecran) => e.page.getByLabel(e.dit('doublons.lien'))
const droite = (e: Ecran) => e.page.locator('.droite')
const aucun = (e: Ecran) => e.page.locator('.milieu').getByText(/^Aucun doublon/)
async function ouvrir(e: Ecran, scene = 'doublons', vitesse?: number) {
  await e.ouvrir(scene, vitesse)
  await e.onglet('doublons').click()
}
async function donner(e: Ecran, lien = e.collection) {
  await champ(e).fill(lien)
  await e.bouton('doublons.chercher').click()
}
async function chercher(e: Ecran, scene?: string, vitesse?: number) {
  await ouvrir(e, scene, vitesse)
  await donner(e)
  await expect(e.page.getByText(e.nomDeLaCollection)).toBeVisible()
}
async function retirer(e: Ecran, scene?: string) {
  await chercher(e, scene)
  await e.bouton('doublons.retirer', { n: 12 }).click()
  await expect(e.bouton('doublons.fait.aller')).toBeEnabled()
}
async function publier(e: Ecran, scene: string) {
  await retirer(e, scene)
  await e.bouton('doublons.fait.aller').click()
  await e.bouton('agir.publier', { n: 13 }).click()
}

test('un seul Content, un lien collé, 12 doublons retirés, puis publié', async ({ e }) => {
  await ouvrir(e)
  await expect(e.page.locator('.milieu .bouton')).toHaveCount(1)
  await expect(e.bouton('doublons.chercher')).toBeDisabled()
  await donner(e)
  await expect(e.page.getByText(/^12 fichiers sont déjà dans un autre Content\./)).toBeVisible()
  await expect(e.enDouble('planche.vtf')).toContainText('Dans « Textures »')
  await expect(e.geste).toHaveText(/^Retirer 12.doublons$/)
  await e.principal.click()
  await expect(
    e.page
      .getByRole('status')
      .filter({ hasText: /^12 doublons retirés\. Publie/ })
      .first(),
  ).toBeVisible()
  await e.bouton('doublons.fait.aller').click()
  await expect(e.onglet('changements')).toHaveAttribute('aria-selected', 'true')
  await expect(e.geste).toHaveText(/^Publier 13.fichiers$/)
  await e.principal.click()
  await expect(e.etat).toHaveText("Publié à l'instant.")
  await expect.poll(() => e.appels('reglerCollection')).toHaveLength(1)
  const [, chemins] = (await e.appel('retirerDoublons')) as [string, string[]]
  expect(chemins).toHaveLength(12)
  expect(new Set(chemins).size).toBe(12)
})

test.describe('la collection', () => {
  for (const [quoi, lien, code] of [
    [
      'introuvable',
      'https://steamcommunity.com/sharedfiles/filedetails/?id=9200100404',
      'collection_introuvable',
    ],
    ['vide', '9200100500', 'collection_vide'],
    ['un Content', '9200100200', 'pas_une_collection'],
  ] as const)
    test(`${quoi} : l’outil le dit, et garde ce qui est écrit`, async ({ e }) => {
      await ouvrir(e)
      await donner(e, lien)
      await expect(e.page.getByText(e.dit(`erreur.${code}.titre`))).toBeVisible()
      await expect(champ(e)).toHaveValue(lien)
      await donner(e)
      await expect(e.page.getByText(e.nomDeLaCollection)).toBeVisible()
      await expect(e.page.getByText(e.dit(`erreur.${code}.titre`))).toHaveCount(0)
    })

  test('la dernière donnée est déjà écrite', async ({ e }) => {
    await ouvrir(e, 'doublons-connus')
    const demande = await champ(e).count()
    if (demande) {
      await expect(champ(e)).toHaveValue(/\?id=9200100000$/)
      await e.bouton('doublons.chercher').click()
    }
    await expect(e.page.getByText(e.nomDeLaCollection)).toBeVisible()
  })

  test('en changer, ou garder la même', async ({ e }) => {
    await chercher(e)
    await e.bouton('doublons.changer').click()
    await champ(e).fill('9200100404')
    await e.bouton('commun.annuler').click()
    await expect(e.page.getByText(e.nomDeLaCollection)).toBeVisible()
    await expect.poll(() => e.appels('reglerCollection')).toHaveLength(1)
  })
})

test.describe('ce qu’on retire', () => {
  test('les identiques sont cochés, les autres non', async ({ e }) => {
    await chercher(e)
    const liste = e.page.getByRole('listbox', { name: e.dit('milieu.doublons') })
    const groupes = liste.getByRole('option', { name: /^(Identiques|Même|Copies)/ })
    await expect(groupes.nth(0)).toHaveAttribute('aria-checked', 'true')
    await expect(groupes.nth(1)).toHaveAttribute('aria-checked', 'false')
    await expect(groupes.nth(2)).toHaveAttribute('aria-checked', 'false')
    await groupes.nth(0).locator('[data-coche]').click()
    await expect(e.principal).toBeDisabled()
    await e.enDouble('planche.vtf').locator('[data-coche]').click()
    await expect(groupes.nth(0)).toHaveAttribute('aria-checked', 'mixed')
    await e.principal.click()
    await expect
      .poll(async () => (await e.appels('retirerDoublons')).map((a) => a[1]))
      .toEqual([['materials/bois/planche.vtf']])
  })

  test('deux fichiers pareils : un seul se montre', async ({ e }) => {
    await chercher(e)
    await e.enDouble('acier').first().click()
    await expect(droite(e).locator('.pastille')).toHaveText(['Ta version'])
    await expect(e.page.getByRole('slider')).toHaveCount(0)
  })

  test('l’autre version à gauche, la sienne à droite', async ({ e }) => {
    await chercher(e)
    await e.page.getByRole('listbox', { name: e.dit('milieu.doublons') }).press('End')
    await e.enDouble('lames.vtf').click()
    const titres = droite(e).locator('.pastille')
    await expect(titres).toHaveCount(2)
    const [gauche, ici] = await Promise.all([0, 1].map((i) => titres.nth(i).boundingBox()))
    expect(gauche!.x).toBeLessThan(ici!.x)
    await expect(titres.nth(1)).toContainText('Ta version')
  })

  test('un fichier a changé : rien ne part, la liste est relue', async ({ e }) => {
    await chercher(e, 'doublons-change')
    const lectures = (await e.appels('doublons')).length
    await e.bouton('doublons.retirer', { n: 12 }).click()
    await expect(e.page.getByText(e.dit('erreur.doublon_change.titre'))).toBeVisible()
    await expect.poll(async () => (await e.appels('doublons')).length).toBeGreaterThan(lectures)
    await expect(e.bouton('doublons.fait.aller')).toHaveCount(0)
  })

  test('le mode lecture montre, et ne retire rien', async ({ e }) => {
    await chercher(e, 'doublons-lecture')
    await expect(e.principal).toHaveAttribute('aria-disabled', 'true')
    await e.principal.click({ force: true })
    expect(await e.appels('retirerDoublons')).toHaveLength(0)
  })
})

test.describe('ce qu’on ne sait pas', () => {
  test('des Contents pas sur ce PC : leur poids, un clic, et « Arrêter »', async ({ e }) => {
    await chercher(e, 'doublons-telecharger', 2)
    const telecharger = e.bouton('doublons.telecharger')
    await expect(e.page.getByText(/ à télécharger/).first()).toBeVisible()
    await telecharger.click()
    await e.page
      .locator('.agir')
      .getByRole('button', { name: e.dit('agir.annuler') })
      .click()
    await expect(telecharger).toBeVisible()
    await telecharger.click()
    await expect(telecharger).toHaveCount(0, { timeout: 15_000 })
    expect((await e.appels('chercherDoublons')).every((a) => a[1] === true)).toBe(true)
  })

  test('rien de comparé n’est jamais « aucun doublon »', async ({ e }) => {
    await chercher(e, 'doublons-loin')
    await expect(e.page.locator('.milieu').getByText(e.dit('doublons.rien_compare'))).toBeVisible()
    await expect(aucun(e)).toHaveCount(0)
  })

  test('les illisibles sont nommés', async ({ e }) => {
    await chercher(e, 'doublons-illisibles')
    await expect(e.page.getByText(/n'(a|ont) pas pu être lus?/).first()).toBeVisible()
    await e.page
      .locator('.agir')
      .getByRole('button', { name: e.dit('agir.voir') })
      .click()
    await expect(droite(e).getByRole('listitem').first()).toBeVisible()
  })

  test('rien trouvé', async ({ e }) => {
    await chercher(e, 'doublons-aucun')
    await expect(aucun(e)).toBeVisible()
    await expect(e.page.locator('.milieu .agir')).toHaveCount(0)
  })
})

test.describe('l’autre Content a changé depuis', () => {
  test('disparu : rien n’est parti, et on remet les fichiers', async ({ e }) => {
    await publier(e, 'doublons-disparu')
    await expect(e.geste).toHaveText('Remettre ces fichiers')
    await e.principal.click()
    await expect(e.bouton('agir.remettre')).toHaveCount(0)
    await expect.poll(() => e.appels('remettreDoublons')).toHaveLength(1)
    await expect(e.page.getByText(e.dit('agir.a_republier'))).toHaveCount(0)
  })

  test('publier quand même ne vaut que pour cet envoi', async ({ e }) => {
    await publier(e, 'doublons-disparu')
    await e.bouton('agir.publier_quand_meme').click()
    await expect(e.etat).toHaveText("Publié à l'instant.")
    const envois = (await e.appels('publier')) as [[{ retraitsConfirmes: boolean }]][]
    expect(envois.map(([[d]]) => d.retraitsConfirmes)).toEqual([false, true])
  })

  test('on ne sait pas : chercher lève le doute', async ({ e }) => {
    await publier(e, 'doublons-inconnu')
    await expect(e.geste).toHaveText('Chercher les doublons')
    await e.principal.click()
    await expect(e.geste).toHaveText(/^Publier 13.fichiers$/)
    await expect
      .poll(async () => (await e.appels('chercherDoublons')).at(-1))
      .toEqual([expect.any(String), true])
  })

  test('pendant l’envoi : c’est en ligne, on remet, puis on publie de nouveau', async ({ e }) => {
    await publier(e, 'doublons-pendant')
    await expect(e.page.getByText(e.dit('agir.publie_malgre'))).toBeVisible()
    await e.bouton('agir.remettre').click()
    await expect(e.page.getByText(e.dit('agir.a_republier'))).toBeVisible()
    await expect(e.geste).toHaveText(/^Publier \d+.fichiers$/)
    await e.principal.click()
    await expect(e.etat).toHaveText("Publié à l'instant.")
    await expect(e.page.getByText(e.dit('agir.a_republier'))).toHaveCount(0)
  })
})

test.describe('dans « Changements »', () => {
  test('un signe, une phrase, et un lien qui y mène', async ({ e }) => {
    await chercher(e)
    await e.onglet('changements').click()
    await expect(e.fichier('planche.vtf').getByRole('img', { name: /Déjà dans/ })).toBeVisible()
    await expect(e.page.getByText(/^9 fichiers sont déjà dans un autre Content\./)).toBeVisible()
    await e.bouton('agir.voir_doublons', { n: 9 }).first().click()
    await expect(e.onglet('doublons')).toHaveAttribute('aria-selected', 'true')
  })
  test('sans dossier, pas d’onglet', async ({ e }) => {
    await e.ouvrir('jour')
    await e.aller(e.nom('ancienne'))
    await expect(e.onglet('fiche')).toBeVisible()
    await expect(e.onglet('doublons')).toHaveCount(0)
  })
})

test('au clavier, du lien au retrait', async ({ e }) => {
  const { page } = e
  await e.ouvrir('doublons')
  await e.onglet('changements').focus()
  await page.keyboard.press('ArrowLeft')
  await expect(e.onglet('doublons')).toBeFocused()
  await champ(e).focus()
  await page.keyboard.type(e.collection)
  await page.keyboard.press('Enter')
  await expect(e.page.getByText(e.nomDeLaCollection)).toBeVisible()
  await expect(e.principal).toBeEnabled()
  await page.keyboard.press('Control+Enter')
  await expect(e.bouton('doublons.fait.aller')).toBeVisible()
})
