import { expect, test } from './base.ts'
import type { Ecran } from './outils.ts'

const gauche = (e: Ecran) => e.page.getByRole('navigation')
const noms = (e: Ecran) => gauche(e).locator('.content .noms b').allTextContents()
const fichiers = (e: Ecran) => e.fichiers.locator('.ligne .noms b').allTextContents()
async function ranger(e: Ecran, ou: 'nav' | '.milieu', tri: string) {
  await e.page.locator(`${ou} .tri`).click()
  await e.page.getByRole('menuitemradio', { name: e.dit(`tri.${tri}`), exact: true }).click()
}

test.describe('la liste des Contents', () => {
  test('le début commun passe sous le nom, et la recherche le trouve', async ({ e }) => {
    await e.ouvrir('numerotes')
    await expect(e.content('Armes')).toContainText('Pack-1')
    await expect(e.titre).toHaveText('Armes')
    await expect(e.etat).toHaveText('Pack-1, publié hier par toi')
    const chercher = e.page.getByLabel(e.dit('gauche.rechercher_content'))
    for (const [mots, nom] of [
      ['pack-15', 'Sons'],
      ['vieux port : vehi', 'Véhicules'],
      ['pack-22-vé', 'Véhicules'],
    ] as const) {
      await chercher.fill(mots)
      await expect.poll(() => noms(e)).toEqual([nom])
    }
  })

  test('sans début commun, le nom reste entier', async ({ e }) => {
    await e.ouvrir('jour')
    await expect(e.content('Map rp_harbor')).toContainText('Léo, il y a 20 min')
    await expect(e.content('Armes')).toContainText('Publié hier')
  })

  test('« À jour » tient sur une ligne, et s’ouvre d’un clic', async ({ e }) => {
    await e.ouvrir('jour')
    const pli = e.contents.getByRole('option', { name: 'À jour, 10 Contents' })
    await expect(e.content('Enseignes')).toHaveCount(0)
    await pli.click()
    await expect(e.content('Enseignes')).toBeVisible()
    await e.content('Enseignes').click()
    await pli.click()
    await expect(e.content('Mobilier')).toHaveCount(0)
    await expect(e.content('Enseignes')).toHaveAttribute('aria-selected', 'true')
  })

  test('publié, un Content reste à l’écran sous « À jour »', async ({ e }) => {
    await e.ouvrir('jour', 12)
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect(e.contents.getByRole('option', { name: 'À jour, 11 Contents' })).toBeVisible()
    await expect(e.content('Armes')).toHaveAttribute('aria-selected', 'true')
  })

  test('le titre du haut suit le défilement', async ({ e }) => {
    await e.page.setViewportSize({ width: 1000, height: 640 })
    await e.ouvrir('trois-cents')
    await e.deplier()
    const haut = gauche(e).locator('.premier h2')
    await expect(haut).toHaveText('À publier')
    await e.contents.evaluate((n) => (n.scrollTop = n.scrollHeight))
    await expect(haut).toHaveText('Pas sur ce PC')
    expect(await e.contents.getByRole('option').count()).toBeLessThan(40)
  })
})

test.describe('l’ordre', () => {
  test('des Contents, dans chaque groupe, et retenu', async ({ e }) => {
    await e.ouvrir('numerotes')
    const publier = async () => (await noms(e)).slice(0, 4)
    await ranger(e, 'nav', 'nom')
    await expect.poll(publier).toEqual(['Armes', 'Phare', 'Phare-textures-communes', 'Véhicules'])
    await ranger(e, 'nav', 'nombre')
    await expect.poll(publier).toEqual(['Phare-textures-communes', 'Phare', 'Armes', 'Véhicules'])
    await ranger(e, 'nav', 'numero')
    await expect.poll(publier).toEqual(['Armes', 'Phare', 'Phare-textures-communes', 'Véhicules'])
    await ranger(e, 'nav', 'taille')
    await e.page.reload()
    await expect(e.titre).toBeVisible()
    await expect(gauche(e).locator('.tri')).toHaveText('Taille')
    await expect.poll(publier).toEqual(['Véhicules', 'Armes', 'Phare', 'Phare-textures-communes'])
  })

  test('« Numéro » n’existe que si les noms en ont un', async ({ e }) => {
    await e.ouvrir('jour')
    await gauche(e).locator('.tri').click()
    await expect(e.page.getByRole('menuitemradio')).toHaveText([
      'Plus récents',
      'Modifiés ici en dernier',
      'Nom',
      'Taille',
      'Nombre de changements',
    ])
  })

  test('au clavier : le menu s’ouvre sur le choix fait, et rend le focus', async ({ e }) => {
    const { page } = e
    await e.ouvrir('jour')
    const tri = gauche(e).locator('.tri')
    await tri.focus()
    await page.keyboard.press('Enter')
    await expect(page.getByRole('menuitemradio', { name: 'Plus récents' })).toBeFocused()
    await page.keyboard.press('ArrowDown')
    await page.keyboard.press('ArrowDown')
    await page.keyboard.press('Enter')
    await expect(tri).toHaveText('Nom')
    await expect(tri).toBeFocused()
    await expect(tri).toHaveAccessibleName('Ordre : Nom')
  })

  test('des fichiers : type, nom, taille, état', async ({ e }) => {
    await e.ouvrir('numerotes')
    const premiers = async () => (await fichiers(e)).slice(0, 3)
    await expect.poll(premiers).toEqual(['lames.vtf', 'claymore.vtf', 'ancienne_lame.vtf'])
    await ranger(e, '.milieu', 'nom')
    await expect.poll(premiers).toEqual(['ancienne_lame.vtf', 'claymore.mdl', 'claymore.vmt'])
    await ranger(e, '.milieu', 'taille')
    await expect.poll(premiers).toEqual(['claymore.vtf', 'claymore.mdl', 'lames.vtf'])
    await ranger(e, '.milieu', 'etat')
    await expect.poll(premiers).toEqual(['claymore.vmt', 'lames.vtf', 'claymore.vtf'])
  })
})

test.describe('les fichiers', () => {
  test('la case du haut vaut pour tous', async ({ e }) => {
    await e.ouvrir('jour')
    const tout = e.page.getByRole('checkbox', { name: e.dit('milieu.tout_cocher') })
    await expect(tout).toBeChecked()
    await expect(tout).toBeEnabled()
    await e.fichier('lames.vtf').locator('[data-coche]').click()
    await expect(tout).toBeChecked({ indeterminate: true })
    await tout.click()
    await expect(e.bouton('agir.publier', { n: 9 })).toBeEnabled()
    await tout.click()
    await expect(e.geste).toHaveText(e.dit('agir.cocher'))
    await expect(e.principal).toBeDisabled()
  })

  test('une case décochée pendant une relecture le reste', async ({ e }) => {
    await e.ouvrir('lent-ouvert', 2)
    const lames = e.fichier('lames.vtf')
    await expect(lames).toHaveAttribute('aria-checked', 'true', { timeout: 15_000 })
    await expect(e.bouton('gauche.verifier')).not.toHaveAttribute('aria-busy', { timeout: 20_000 })
    const lectures = async () => (await e.appels('changements')).length
    const avant = await lectures()
    await e.bouton('gauche.verifier').click()
    await expect.poll(lectures, { timeout: 15_000, intervals: [50] }).toBeGreaterThan(avant)
    await lames.locator('[data-coche]').click()
    await expect(lames).toHaveAttribute('aria-checked', 'false')
    await e.page.waitForTimeout(4000)
    await expect(lames).toHaveAttribute('aria-checked', 'false')
  })

  test('coché, un fichier retiré du dossier le dit tout de suite à droite', async ({ e }) => {
    await e.ouvrir('textures')
    await e.fichiers.press('End')
    const droite = e.page.locator('.droite')
    await e.fichier('essais.pcf').click()
    await expect(droite).toContainText(e.dit('apercu.fichier_a_retirer'))
    await e.fichier('essais.pcf').locator('[data-coche]').click()
    await expect(droite).toContainText(e.dit('apercu.fichier_retire'))
  })

  test('une longue liste a un titre par type, avec sa case', async ({ e }) => {
    await e.ouvrir('doublons')
    const sons = e.fichiers.getByRole('option', { name: /^Sons, 2 fichiers/ })
    await e.fichiers.press('End')
    await expect(sons).toHaveAttribute('aria-checked', 'true')
    await sons.locator('[data-coche]').click()
    await expect(e.bouton('agir.publier', { n: 17 })).toBeEnabled()
  })

  test('une texture se voit, le reste a son signe', async ({ e }) => {
    await e.ouvrir('jour')
    await expect(e.fichier('lames.vtf').locator('img')).toBeVisible()
    await expect(e.fichier('parade_1').locator('img')).toHaveCount(0)
    await expect(e.fichier('parade_1').locator('svg')).toBeVisible()
    const demandes = (await e.appels('vignettes')).filter(([, , chemins]) =>
      (chemins as string[]).includes('materials/armes/lames.vtf'),
    )
    expect(demandes).toHaveLength(1)
    const chemins = demandes[0]![2] as string[]
    expect(chemins).toContain('materials/armes/claymore.vtf')
    expect(chemins.filter((c) => !c.endsWith('.vtf'))).toEqual([])
  })

  test('10 000 fichiers : seules les lignes à l’écran existent et se lisent', async ({ e }) => {
    await e.ouvrir('enorme')
    await e.content('Véhicules').click()
    await expect(e.fichiers).toBeVisible()
    await e.fichiers.evaluate(async (n) => {
      for (let i = 0; i < 60; i++) {
        n.scrollTop += 2000
        await new Promise(requestAnimationFrame)
      }
    })
    await expect(e.fichiers.locator('img').first()).toBeVisible()
    expect(await e.fichiers.getByRole('option').count()).toBeLessThan(40)
    const lues = (await e.appels('vignettes')).flatMap(([, , chemins]) => chemins as string[])
    expect(lues.length).toBeLessThan(400)
  })
})

test.describe('la texture en grand', () => {
  const barre = (e: Ecran) => e.page.getByRole('slider')

  test('la barre se glisse, et se déplace au clavier', async ({ e }) => {
    const { page } = e
    await e.ouvrir('jour')
    await expect(barre(e)).toHaveAttribute('aria-valuenow', '50')
    await barre(e).focus()
    await page.keyboard.press('ArrowLeft')
    await expect(barre(e)).toHaveAttribute('aria-valuenow', '48')
    await page.keyboard.press('Shift+ArrowRight')
    await expect(barre(e)).toHaveAttribute('aria-valuenow', '58')
    await page.keyboard.press('Home')
    await expect(barre(e)).toHaveAttribute('aria-valuetext', /^0.% en ligne$/)

    const place = (await page.locator('.toile').boundingBox())!
    await page.mouse.move(place.x + place.width * 0.4, place.y + 200)
    await page.mouse.down()
    await expect(barre(e)).toHaveAttribute('aria-valuenow', '40')
    await page.mouse.move(place.x + place.width * 0.75, place.y + 260, { steps: 4 })
    await expect(barre(e)).toHaveAttribute('aria-valuenow', '75')
    await page.mouse.move(place.x + place.width + 300, place.y + 260)
    await page.mouse.up()
    await expect(barre(e)).toHaveAttribute('aria-valuenow', '100')
    await page.mouse.move(place.x + 50, place.y + 260)
    await expect(barre(e)).toHaveAttribute('aria-valuenow', '100')
  })

  test('elle remplit la place, sauf si l’on y perdrait', async ({ e }) => {
    await e.ouvrir('textures')
    const boite = async () => {
      const image = (await e.page.locator('.toile img').last().boundingBox())!
      const toile = (await e.page.locator('.toile').boundingBox())!
      return { image, toile }
    }
    await e.fichier('agrandie').click()
    await expect(e.page.locator('.toile img')).toHaveCount(2)
    let { image, toile } = await boite()
    expect(image.width).toBeGreaterThanOrEqual(toile.width - 1)
    expect(image.height).toBeGreaterThanOrEqual(toile.height - 1)

    await e.fichier('bandeau').click()
    await expect(e.page.getByText('2048 × 512')).toBeVisible()
    ;({ image, toile } = await boite())
    expect(image.width / image.height).toBeCloseTo(4, 1)
    expect(image.width).toBeLessThanOrEqual(toile.width + 1)

    await e.fichier('icone').click()
    await expect(e.page.locator('.toile img.nette')).toHaveCount(2)
    ;({ image } = await boite())
    expect(image.width % 16).toBe(0)
    expect(image.width).toBeLessThanOrEqual(384)
  })

  test('une texture sans image dit pourquoi, et la taille du Content reste', async ({ e }) => {
    await e.ouvrir('textures')
    await e.fichier('toile').click()
    await expect(e.page.getByText(e.dit('apercu.sans_image'))).toBeVisible()
    for (const onglet of ['historique', 'fiche', 'doublons', 'changements'] as const) {
      await e.onglet(onglet).click()
      await expect(e.page.locator('.droite footer')).toContainText('1,32 Go sur 4 Go')
    }
  })
})

test.describe('la flèche', () => {
  const lire = (e: Ecran) =>
    e.page.evaluate(() => {
      const marche = document.querySelector('.milieu .marche')
      return marche ? Number(getComputedStyle(marche).getPropertyValue('--part')) : null
    })

  test('avance dans le bouton pendant l’envoi', async ({ e }) => {
    await e.ouvrir('jour', 1)
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect.poll(() => lire(e)).toBeGreaterThan(0.3)
    const avant = (await lire(e))!
    await expect.poll(() => lire(e)).toBeGreaterThan(avant + 0.1)
    await expect(e.page.locator('.milieu .fait')).toContainText('Publication')
  })

  test('sans mouvement, rien ne se déplace', async ({ e }) => {
    await e.page.emulateMedia({ reducedMotion: 'reduce' })
    await e.ouvrir('jour', 1)
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect.poll(() => lire(e)).toBeGreaterThan(0.2)
    const styles = await e.page.locator('.milieu .marche').evaluate((marche) => {
      const fleche = getComputedStyle(marche.querySelector('.fleche')!)
      return [getComputedStyle(marche).transitionProperty, fleche.transform, fleche.animationName]
    })
    expect(styles[0]).toBe('none')
    expect(styles[1]).toBe('none')
    expect(styles[2]).toContain('respirer')
  })
})
