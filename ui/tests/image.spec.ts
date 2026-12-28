import { readFileSync } from 'node:fs'
import { conf, expect, test } from './base.ts'
import type { Ecran } from './outils.ts'

const PNG = 'data:image/png;base64,'

const dansLaBoite = (e: Ecran) => e.boite.locator('.cadre img')
const dansLAccord = (e: Ecran) => e.page.locator('.accord .cadre img')
const titre = (e: Ecran) => e.boite.getByLabel(e.dit('ajouter.titre_du_content'))
async function nouveau(e: Ecran) {
  await e.ouvrir('jour')
  await e.plus('nouveau')
  await e.choisira('D:\\contents\\Château')
  await e.dansLaBoite('commun.parcourir').click()
  await expect(titre(e)).toHaveValue('Château')
  await expect(dansLaBoite(e)).toBeVisible()
}
const creations = async (e: Ecran) =>
  (await e.appels('creerContent')).map((a) => a[0] as Record<string, string | null>)

test.describe('publier un nouveau Content', () => {
  test('l’image suit le titre, dit le nom de l’outil, et part telle quelle', async ({ e }) => {
    await nouveau(e)
    await expect(
      e.boite.getByText(`Image faite avec le titre. Elle porte le nom de ${conf.productName}.`),
    ).toBeVisible()
    const vues = new Set([await dansLaBoite(e).getAttribute('src')])
    await titre(e).focus()
    await e.page.keyboard.press('End')
    for (const lettre of ' V2') {
      await e.page.keyboard.type(lettre)
      vues.add(await dansLaBoite(e).getAttribute('src'))
    }
    expect(vues.size).toBe(3)
    const montree = (await dansLaBoite(e).getAttribute('src'))!
    await e.dansLaBoite('ajouter.publier').click()
    await expect(e.boite).toHaveCount(0)
    const [creation] = await creations(e)
    expect(creation).toMatchObject({ titre: 'Château V2', image: null, imageDessinee: montree })

    expect(montree.startsWith(PNG)).toBe(true)
    const octets = Buffer.from(montree.slice(PNG.length), 'base64')
    expect(octets.subarray(1, 4).toString()).toBe('PNG')
    expect([octets.readUInt32BE(16), octets.readUInt32BE(20)]).toEqual([512, 512])
    expect(octets.length).toBeLessThan(200_000)
  })

  test('« Sans image » : rien ne part, et l’image peut revenir', async ({ e }) => {
    await nouveau(e)
    const sans = e.boite.getByRole('checkbox', { name: e.dit('ajouter.sans_image') })
    await sans.check()
    await expect(dansLaBoite(e)).toHaveCount(0)
    await expect(e.boite.getByText(e.dit('ajouter.pas_d_image'))).toBeVisible()
    await expect(sans).toBeFocused()
    await sans.uncheck()
    await expect(dansLaBoite(e)).toBeVisible()
    await sans.check()
    await titre(e).fill('Château fort')
    await expect(dansLaBoite(e)).toHaveCount(0)
    await e.dansLaBoite('ajouter.publier').click()
    await expect(e.boite).toHaveCount(0)
    expect((await creations(e))[0]).toMatchObject({ image: null, imageDessinee: null })
  })

  test('une image choisie passe avant, et se retire', async ({ e }) => {
    await nouveau(e)
    const dessinee = await dansLaBoite(e).getAttribute('src')
    const choisir = e.dansLaBoite('ajouter.choisir_image')
    await choisir.click()
    await expect(e.boite.getByText('foret.png')).toBeVisible()
    await expect(e.boite.getByText(conf.productName)).toHaveCount(0)
    await e.dansLaBoite('ajouter.retirer_image').click()
    await expect(dansLaBoite(e)).toHaveAttribute('src', dessinee!)
    await choisir.click()
    await expect(e.boite.getByText('foret.png')).toBeVisible()
    await e.dansLaBoite('ajouter.publier').click()
    await expect(e.boite).toHaveCount(0)
    const [creation] = await creations(e)
    expect(creation).toMatchObject({ image: 'C:\\images\\foret.png', imageDessinee: null })
  })

  test('après un refus, la même repart', async ({ e }) => {
    await nouveau(e)
    await titre(e).fill('refus')
    await e.dansLaBoite('ajouter.publier').click()
    await expect(e.boite.getByRole('alert')).toBeVisible()
    await e.dansLaBoite('ajouter.publier').click()
    await expect.poll(async () => (await creations(e)).length).toBe(2)
    const [une, deux] = await creations(e)
    expect(une!.imageDessinee).toContain(PNG)
    expect(deux!.imageDessinee).toBe(une!.imageDessinee)
  })

  test('une police qui tarde ne change pas l’image', async ({ e, page }) => {
    await nouveau(e)
    const attendue = await dansLaBoite(e).getAttribute('src')
    await page.route(/titres.*\.woff2/, async (route) => {
      await new Promise((suite) => setTimeout(suite, 4000))
      await route.continue()
    })
    await nouveau(e)
    await expect(dansLaBoite(e)).toHaveAttribute('src', attendue!)
  })
})

test.describe('l’accord de l’assistant', () => {
  const oui = (e: Ecran) =>
    e.page.locator('.accord').getByRole('button', { name: e.dit('assistant.oui.creer') })
  const reponse = async (e: Ecran) => {
    await expect.poll(async () => (await e.appels('repondreAssistant')).length).toBe(1)
    return await e.appel('repondreAssistant')
  }

  test('il montre l’image, et envoie celle-là', async ({ e }) => {
    await nouveau(e)
    const dansLAutreBoite = await dansLaBoite(e).getAttribute('src')
    await e.ouvrir('assistant-creer')
    await expect(dansLAccord(e)).toBeVisible()
    await expect(e.page.locator('.accord')).toContainText(
      `Elle porte le nom de ${conf.productName}`,
    )
    const montree = await dansLAccord(e).getAttribute('src')
    expect(montree).toBe(dansLAutreBoite)
    await oui(e).click()
    expect((await reponse(e)).slice(1)).toEqual([true, montree])
  })

  test('« Sans image » vaut aussi ici', async ({ e }) => {
    await e.ouvrir('assistant-creer')
    await e.page.locator('.accord').getByRole('checkbox', { name: 'Sans image' }).check()
    await expect(dansLAccord(e)).toHaveCount(0)
    await oui(e).click()
    expect((await reponse(e)).slice(1)).toEqual([true, null])
  })

  test('un refus et les autres demandes n’en envoient pas', async ({ e }) => {
    await e.ouvrir('assistant-creer')
    await expect(dansLAccord(e)).toBeVisible()
    await e.page
      .locator('.accord')
      .getByRole('button', { name: e.dit('assistant.refuser') })
      .click()
    expect((await reponse(e)).slice(1)).toEqual([false, null])
    await e.ouvrir('assistant')
    const publier = e.page
      .locator('.accord')
      .getByRole('button', { name: e.dit('assistant.oui.publier'), exact: true })
    await expect(publier).toBeEnabled({ timeout: 10_000 })
    await expect(dansLAccord(e)).toHaveCount(0)
    await publier.click()
    expect((await reponse(e)).slice(1)).toEqual([true, null])
  })
})

test('les titres difficiles : une encre dans la flèche, rien dehors', async ({ e, page }) => {
  await nouveau(e)
  const mesurer = (vide: string, pleine: string) =>
    page.evaluate(
      async (adresses) => {
        const [a, b] = await Promise.all(
          adresses.map(async (src) => {
            const image = new Image()
            image.src = src
            await image.decode()
            const c = new OffscreenCanvas(512, 512).getContext('2d')!
            c.drawImage(image, 0, 0)
            return c.getImageData(0, 0, 512, 512).data
          }),
        )
        let dedans = 0
        let dehors = 0
        for (let y = 0; y < 512; y++)
          for (let x = 0; x < 512; x++) {
            const i = 4 * (y * 512 + x)
            const change = [0, 1, 2].some((k) => Math.abs(a![i + k]! - b![i + k]!) > 24)
            if (!change) continue
            const droite = 262 + 188 - Math.abs(y - 188) - 12
            if (x >= 12 && x <= droite && y >= 12 && y <= 364) dedans++
            else dehors++
          }
        return { dedans, dehors }
      },
      [vide, pleine],
    )
  const lire = async (texte: string) => {
    await titre(e).fill(texte)
    return (await dansLaBoite(e).getAttribute('src'))!
  }
  const vide = await lire('')
  await expect(e.dansLaBoite('ajouter.publier')).toBeDisabled()
  expect(await lire('   ')).toBe(vide)
  for (const texte of [
    'i',
    'Modèles de personnages, armes blanches, véhicules de police, textures de la ville basse et sons, partie 2',
    'Donaudampfschifffahrtsgesellschaftskapit',
    'W'.repeat(128),
    '武器和车辆纹理合集第二部分',
    '古い港の武器と乗り物のテクスチャ集・パート2',
    'أسلحة ومركبات الميناء القديم',
    'Оружие и транспорт старого порта',
    '🔥⚔️ Armes 🔥',
    '🔥'.repeat(20),
  ]) {
    const { dedans, dehors } = await mesurer(vide, await lire(texte))
    expect(dehors, texte).toBe(0)
    expect(dedans, texte).toBeGreaterThan(texte === 'i' ? 300 : 3000)
  }
})

test('la version des réglages est celle du paquet', async ({ e }) => {
  await e.ouvrir('jour')
  await e.bouton('gauche.reglages').click()
  await expect(
    e.boite.getByText(e.dit('reglages.version', { version: conf.version })),
  ).toBeVisible()
  const cargo = readFileSync(new URL('../../Cargo.toml', import.meta.url), 'utf8')
  expect(/^version = "(.+)"$/m.exec(cargo)?.[1]).toBe(conf.version)
})
