import { conf, expect, test } from './base.ts'
import type { Ecran } from './outils.ts'

const outil = conf.productName
const [majeure, mineure] = conf.version.split('.').map(Number) as [number, number]
const NEUVE = `${majeure}.${mineure + 1}.0`

const ligne = (e: Ecran) => e.page.locator('[data-maj]')
const bouton = (e: Ecran, cle: string) =>
  ligne(e).getByRole('button', { name: e.dit(cle), exact: true })
const installations = async (e: Ecran) => (await e.appels('installerMiseAJour')).length
const reglages = (e: Ecran) => e.bouton('gauche.reglages').click()

test('quand la fonction n’existe pas, rien n’en parle', async ({ e }) => {
  await e.ouvrir('jour')
  await e.page.waitForTimeout(800)
  await expect(ligne(e)).toHaveCount(0)
  await reglages(e)
  await expect(e.boite.getByText(`Version ${conf.version}`, { exact: true })).toBeVisible()
  await expect(e.boite.getByText(/mises? à jour/i)).toHaveCount(0)
  const appels = await e.page.evaluate(() =>
    (window as unknown as { essai: { appels: { nom: string }[] } }).essai.appels.map((a) => a.nom),
  )
  expect(appels.filter((nom) => nom.includes('MiseAJour'))).toEqual(['lireMiseAJour'])
})

test.describe('à l’ouverture', () => {
  test('rien pendant la recherche, rien quand tout est à jour', async ({ e }) => {
    for (const scene of ['maj-a-jour', 'maj-hors-ligne']) {
      await e.ouvrir(scene, 1)
      for (let i = 0; i < 12; i++) {
        await expect(e.page.locator('.bande')).toHaveCount(0)
        await e.page.waitForTimeout(250)
      }
    }
  })

  test('une ligne la propose, sans boîte, et rien ne se télécharge seul', async ({ e }) => {
    await e.ouvrir('maj')
    await expect(ligne(e)).toContainText(`${outil} ${NEUVE} est disponible.`)
    await expect(e.boite).toHaveCount(0)
    await expect(e.principal).toBeEnabled()
    await expect(bouton(e, 'maj.installer')).toHaveAttribute('data-retenu', 'true')
    await expect(bouton(e, 'maj.installer')).toBeEnabled()
    expect(await installations(e)).toBe(0)
  })

  test('« Plus tard » : elle ne revient qu’à l’ouverture suivante', async ({ e }) => {
    await e.ouvrir('maj')
    await bouton(e, 'maj.plus_tard').click()
    await expect(ligne(e)).toHaveCount(0)
    await reglages(e)
    await e.dansLaBoite('maj.chercher').click()
    await expect(e.dansLaBoite('maj.chercher')).not.toHaveAttribute('aria-busy')
    await expect(e.dansLaBoite('maj.installer')).toBeVisible()
    await e.dansLaBoite('commun.fermer').click()
    await expect(ligne(e)).toHaveCount(0)
    await e.page.reload()
    await expect(ligne(e)).toContainText('est disponible.')
  })
})

test('les notes sont du texte, jamais du HTML', async ({ e, page }) => {
  await e.ouvrir('maj-piege')
  await bouton(e, 'maj.nouveautes').click()
  await expect(e.boite.getByRole('heading')).toHaveText(`Nouveautés de ${outil} ${NEUVE}`)
  const notes = e.boite.locator('.copiable')
  await expect(notes).toContainText('<img src=x onerror=alert(1)><b>gras</b> xe.vtf')
  await expect(notes.locator('*')).toHaveCount(0)
  await page.setViewportSize({ width: 1000, height: 640 })
  await expect(e.dansLaBoite('maj.installer')).toBeInViewport({ ratio: 1 })
  expect(await notes.evaluate((n) => n.scrollWidth <= n.clientWidth)).toBe(true)

  await e.ouvrir('maj-sans-notes')
  await expect(bouton(e, 'maj.installer')).toBeVisible()
  await expect(bouton(e, 'maj.nouveautes')).toHaveCount(0)
})

test.describe('mettre à jour', () => {
  test('un seul clic : la flèche avance, dit le poids, et l’outil revient', async ({ e }) => {
    const { page } = e
    await e.ouvrir('maj', 2)
    await bouton(e, 'maj.installer').click()
    const barre = ligne(e).getByRole('progressbar')
    await expect(ligne(e)).toContainText(`${outil} va se fermer, puis se rouvrir tout seul.`)
    await expect(barre).toHaveAccessibleName('Téléchargement')
    await expect(barre).toHaveAttribute('aria-valuetext', /^[\d,]+.Mo sur 38,2.Mo$/)
    const lire = async () => Number(await barre.getAttribute('aria-valuenow'))
    const avant = await lire()
    await expect.poll(lire).toBeGreaterThan(avant)
    await expect(ligne(e).getByRole('button')).toHaveCount(0)
    await expect(ligne(e)).toContainText(`${outil} va se rouvrir.`)
    await expect.poll(() => installations(e)).toBe(1)

    await expect(ligne(e)).toContainText(`${outil} est à jour : ${NEUVE}.`, { timeout: 10_000 })
    await bouton(e, 'maj.nouveautes').click()
    await expect(e.boite).toContainText("Les textures s'ouvrent deux fois plus vite.")
    await expect(e.dansLaBoite('maj.installer')).toHaveCount(0)
    await e.dansLaBoite('commun.fermer').click()
    await bouton(e, 'commun.fermer').click()
    await expect(ligne(e)).toHaveCount(0)
    await page.waitForTimeout(1500)
    await expect(ligne(e)).toHaveCount(0)
  })

  test('sans poids annoncé, elle dit ce qui est reçu', async ({ e }) => {
    await e.ouvrir('maj-sans-poids', 2)
    await bouton(e, 'maj.installer').click()
    const barre = ligne(e).getByRole('progressbar')
    await expect(barre).toHaveAttribute('aria-valuetext', /^[\d,]+.Mo$/)
    await expect(barre).not.toHaveAttribute('aria-valuenow')
  })

  test('depuis les nouveautés', async ({ e }) => {
    await e.ouvrir('maj', 3)
    await bouton(e, 'maj.nouveautes').click()
    await e.dansLaBoite('maj.installer').click()
    await expect(e.boite).toHaveCount(0)
    await expect(ligne(e).getByRole('progressbar')).toBeVisible()
  })

  test('au clavier, le focus reste dans la ligne', async ({ e }) => {
    await e.ouvrir('maj', 2)
    await expect(bouton(e, 'maj.installer')).toBeEnabled()
    await bouton(e, 'maj.installer').focus()
    await e.page.keyboard.press('Enter')
    await expect(ligne(e).getByRole('progressbar')).toBeVisible()
    await expect(ligne(e).locator(':focus')).toHaveCount(1)
  })
})

test.describe('ce qui la fait attendre', () => {
  const attend = (e: Ecran) => ligne(e).locator('.attend')

  test('un travail : elle reste proposée, et la phrase part avec lui', async ({ e }) => {
    await e.ouvrir('maj', 2)
    await expect(bouton(e, 'maj.installer')).toBeEnabled()
    await e.principal.click()
    await bouton(e, 'maj.installer').click()
    await expect(attend(e)).toContainText('Attends la fin de ce qui est en cours')
    await expect(ligne(e)).toContainText(`${outil} ${NEUVE} est disponible.`)
    await expect(bouton(e, 'maj.installer')).toBeEnabled()
    await expect(e.etat).toHaveText("Publié à l'instant.", { timeout: 15_000 })
    await expect(attend(e)).toHaveText('')
    await bouton(e, 'maj.installer').click()
    await expect(ligne(e).getByRole('progressbar')).toBeVisible()
  })

  test('un travail commencé pendant le téléchargement', async ({ e }) => {
    await e.ouvrir('maj', 1)
    await bouton(e, 'maj.installer').click()
    await e.page.waitForTimeout(2500)
    await e.principal.click()
    await expect(attend(e)).toContainText("L'outil travaille encore", { timeout: 10_000 })
    await expect(bouton(e, 'maj.installer')).toBeVisible()
  })

  test('la demande d’un assistant', async ({ e, page }) => {
    await e.ouvrir('maj-demande')
    await expect(page.locator('.accord .plein')).toBeEnabled({ timeout: 10_000 })
    await page.keyboard.press('Escape')
    await bouton(e, 'maj.installer').click()
    await expect(attend(e)).toContainText("Réponds d'abord à sa demande")
    await e.bouton('assistant.voir').click()
    await page
      .locator('.accord')
      .getByRole('button', { name: e.dit('assistant.refuser') })
      .click()
    await expect(attend(e)).toHaveText('')
    await expect(bouton(e, 'maj.installer')).toBeVisible()
  })
})

test.describe('après un échec', () => {
  for (const [scene, phrase, reessayer] of [
    ['maj-coupee', "Le téléchargement de la mise à jour s'est arrêté.", true],
    ['maj-refusee', "La mise à jour reçue n'est pas la bonne.", true],
    ['maj-ancienne', 'Cette mise à jour est une version plus ancienne.', false],
  ] as const)
    test(scene, async ({ e }) => {
      await e.ouvrir(scene, 3)
      await bouton(e, 'maj.installer').click()
      await expect(ligne(e)).toContainText(phrase)
      await expect(ligne(e)).toContainText("Rien n'a été installé.")
      await bouton(e, 'maj.page').click()
      await expect.poll(() => e.appels('ouvrirPageMiseAJour')).toHaveLength(1)
      await expect(bouton(e, 'agir.reessayer')).toHaveCount(reessayer ? 1 : 0)
      if (!reessayer) return
      await bouton(e, 'agir.reessayer').click()
      await expect(ligne(e)).toContainText(`${outil} va se rouvrir.`)
      await expect.poll(() => installations(e)).toBe(2)
    })

  test('à l’ouverture : « Réessayer » cherche d’abord, puis installe', async ({ e }) => {
    await e.ouvrir('maj-ratee', 0.5)
    await expect(ligne(e)).toContainText(`La version ${NEUVE} n'a pas été installée.`)
    await bouton(e, 'agir.reessayer').click()
    await expect(ligne(e).getByRole('progressbar')).toBeVisible({ timeout: 10_000 })
    await expect.poll(() => e.appels('chercherMiseAJour')).toHaveLength(1)
    await expect.poll(() => installations(e)).toBe(1)
  })

  test('« Plus tard » la ferme aussi', async ({ e }) => {
    await e.ouvrir('maj-ratee')
    await bouton(e, 'maj.plus_tard').click()
    await e.page.waitForTimeout(800)
    await expect(ligne(e)).toHaveCount(0)
  })
})

test.describe('les réglages', () => {
  test('la version, la date, et une recherche', async ({ e }) => {
    await e.ouvrir('maj-a-jour', 0.4)
    await reglages(e)
    await expect(e.boite.getByText(e.dit('maj.jamais'))).toBeVisible()
    await expect(e.boite.getByText(`Version ${conf.version}`, { exact: true })).toHaveCount(1)
    await e.dansLaBoite('maj.chercher').click()
    await expect(e.dansLaBoite('maj.chercher')).toHaveAttribute('aria-busy', 'true')
    await expect(e.boite.getByText(`Version ${conf.version}. C'est la dernière.`)).toBeVisible()
    await expect(e.boite.getByText("Dernière recherche : à l'instant")).toBeVisible()
    await expect(ligne(e)).toHaveCount(0)
  })

  test('cochée au départ, la recherche seule se décoche', async ({ e }) => {
    await e.ouvrir('maj-a-jour')
    await reglages(e)
    const seule = e.boite.getByRole('checkbox', { name: e.dit('maj.a_l_ouverture') })
    await expect(seule).toBeChecked()
    await seule.uncheck()
    await expect.poll(() => e.appels('ecrireReglages')).toMatchObject([[{ chercheMaj: false }]])
    await expect(seule).not.toBeChecked()
  })

  test('décochée, rien ne part sans un clic', async ({ e }) => {
    await e.ouvrir('maj-a-la-main')
    await reglages(e)
    await e.page.waitForTimeout(800)
    await expect(e.boite.getByText(e.dit('maj.jamais'))).toBeVisible()
    expect(await e.appels('chercherMiseAJour')).toHaveLength(0)
    await e.dansLaBoite('maj.chercher').click()
    await expect(e.dansLaBoite('maj.installer')).toBeVisible()
  })

  test('hors ligne, elle dit pourquoi, là où l’on a cliqué', async ({ e }) => {
    await e.ouvrir('maj-hors-ligne')
    await reglages(e)
    await e.dansLaBoite('maj.chercher').click()
    await expect(e.boite.getByRole('alert')).toContainText(
      'Impossible de chercher une nouvelle version',
    )
    await expect(ligne(e)).toHaveCount(0)
  })

  test('elle s’installe aussi d’ici', async ({ e }) => {
    await e.ouvrir('maj', 3)
    await expect(ligne(e)).toBeVisible()
    await reglages(e)
    await e.dansLaBoite('maj.installer').click()
    await expect(e.boite.getByRole('progressbar')).toHaveAccessibleName('Téléchargement')
    await expect(e.dansLaBoite('maj.chercher')).toBeDisabled()
  })
})
