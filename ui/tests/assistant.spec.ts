import { expect, test } from './base.ts'
import type { Ecran } from './outils.ts'

const boite = (e: Ecran) => e.page.locator('.accord')
const oui = (e: Ecran, action = 'publier') =>
  boite(e).getByRole('button', { name: e.dit(`assistant.oui.${action}`), exact: true })
const non = (e: Ecran) => boite(e).getByRole('button', { name: e.dit('assistant.refuser') })
const bande = (e: Ecran) => e.page.locator('.bande')
const reponses = (e: Ecran) => e.appels('repondreAssistant')
async function reglages(e: Ecran) {
  await e.bouton('gauche.reglages').click()
  await e.dansLaBoite('assistant.regler').click()
  await expect(e.boite.getByRole('heading')).toHaveText(e.dit('assistant.titre'))
}

test.describe('ses droits', () => {
  test('arrêté au départ, et rien n’en parle', async ({ e }) => {
    await e.ouvrir('jour')
    await expect(bande(e)).toHaveCount(0)
    await reglages(e)
    await expect(e.boite.getByRole('radio', { name: /^Arrêté/ })).toBeChecked()
    await expect(e.boite.getByRole('checkbox')).toHaveCount(0)
  })

  test('« Autoriser » vaut pour les Contents cochés, dans l’ordre des clics', async ({ e }) => {
    await e.ouvrir('jour')
    await reglages(e)
    await e.boite.getByRole('radio', { name: /^Autoriser/ }).check()
    await expect(e.boite.getByText(e.dit('assistant.aucun_coche'))).toBeVisible()
    for (const nom of ['Armes', 'Sons', 'Armes', 'Véhicules'])
      await e.boite.getByRole('checkbox', { name: nom, exact: true }).click()
    await expect(e.boite.getByRole('checkbox', { name: 'Armes', exact: true })).not.toBeChecked()
    await expect(e.boite.getByRole('checkbox', { name: 'Sons', exact: true })).toBeChecked()
    await expect.poll(async () => (await e.appels('reglerAssistant')).at(-1)![1]).toHaveLength(2)
    const appels = (await e.appels('reglerAssistant')) as [string, string[]][]
    expect(appels[0]).toEqual(['autoriser', []])
    await e.boite.getByRole('radio', { name: /^Regarder/ }).check()
    await expect
      .poll(async () => (await e.appels('reglerAssistant')).at(-1))
      .toEqual(['regarder', appels.at(-1)![1]])
  })

  test('la configuration se copie', async ({ e }) => {
    await e.ouvrir('jour')
    await reglages(e)
    await e.dansLaBoite('assistant.copier').click()
    await expect(e.dansLaBoite('assistant.copiee')).toBeVisible()
    const [texte] = (await e.appel('copier')) as [string]
    expect(Object.values(JSON.parse(texte).mcpServers)).toEqual([
      expect.objectContaining({ args: ['--mcp'] }),
    ])
  })

  test('le mode lecture passe avant', async ({ e }) => {
    await e.ouvrir('assistant-lecture')
    await expect(bande(e).getByText(/Il peut seulement regarder/)).toBeVisible()
    await reglages(e)
    await expect(e.boite.getByText(e.dit('assistant.mode_lecture'))).toBeVisible()
  })
})

test.describe('sa présence', () => {
  test('une bande le dit, et le coupe', async ({ e }) => {
    await e.ouvrir('assistant-regarder')
    await expect(bande(e)).toHaveText(
      /«.Mon assistant.» est connecté\. Il peut seulement regarder\./,
    )
    await e.bouton('assistant.couper').click()
    await expect(bande(e)).toHaveText(new RegExp(e.dit('assistant.coupe').replace(/[^\w ]/g, '.')))
    await expect.poll(() => e.appels('couperAssistant')).toHaveLength(1)
    await reglages(e)
    await expect(e.boite.getByRole('radio', { name: /^Arrêté/ })).toBeChecked()
  })
  test('plusieurs à la fois', async ({ e }) => {
    await e.ouvrir('assistant-deux')
    await expect(bande(e).getByText(/^2 assistants sont connectés/)).toBeVisible()
  })
  test('couper refuse aussi ce qui attendait', async ({ e }) => {
    await e.ouvrir('assistant-file')
    await expect(boite(e)).toBeVisible()
    await e.page.keyboard.press('Escape')
    await expect(bande(e)).toHaveText(/3 demandes attendent ta réponse/)
    await e.bouton('assistant.couper').click()
    await expect(boite(e)).toHaveCount(0)
    expect(await e.appels('publier')).toHaveLength(0)
  })
})

test.describe('couper', () => {
  const continue_ = (e: Ecran) => e.dit('assistant.envoi_en_cours')

  test('ne dit rien de plus quand rien ne part', async ({ e }) => {
    await e.ouvrir('assistant-regarder')
    await expect(bande(e)).toContainText('peut seulement regarder')
    await expect(bande(e)).not.toContainText(continue_(e))
  })

  test('un envoi demandé par l’assistant continue, et c’est dit', async ({ e }) => {
    await e.ouvrir('assistant', 1)
    await expect(bande(e)).not.toContainText(continue_(e))
    await expect(oui(e)).toBeEnabled()
    await oui(e).click()
    await expect(bande(e)).toContainText(continue_(e))
    await e.bouton('assistant.couper').click()
    await expect(bande(e)).toContainText(e.dit('assistant.coupe_pendant_envoi'))
    await expect(e.etat).toHaveText("Publié à l'instant.", { timeout: 15_000 })
  })

  test('une fois parti, la phrase s’en va', async ({ e }) => {
    await e.ouvrir('assistant', 3)
    await expect(oui(e)).toBeEnabled()
    await oui(e).click()
    await expect(bande(e)).toContainText(continue_(e))
    await expect(e.etat).toHaveText("Publié à l'instant.", { timeout: 15_000 })
    await expect(bande(e)).not.toContainText(continue_(e))
  })

  test('mon envoi à moi n’en parle pas', async ({ e }) => {
    await e.ouvrir('assistant-regarder', 1)
    await expect(bande(e)).toHaveCount(1)
    await e.content('Armes').click()
    await e.bouton('agir.publier', { n: 9 }).click()
    await expect(e.page.getByRole('progressbar').first()).toBeVisible()
    await expect(bande(e)).not.toContainText(continue_(e))
    await e.bouton('assistant.couper').click()
    await expect(bande(e)).toContainText(e.dit('assistant.coupe'))
  })
})

test.describe('sa demande', () => {
  test('dit exactement ce qui va partir, puis part', async ({ e }) => {
    await e.ouvrir('assistant')
    await expect(boite(e).getByRole('heading')).toHaveText(
      /^L'assistant veut publier 9 fichiers dans «.Armes.»\.$/,
    )
    await expect(boite(e).locator('blockquote')).toHaveText(
      'Ajoute la claymore et ses sons. Refait les lames.',
    )
    await expect(boite(e).getByText('7 ajoutés et 2 modifiés, 12,1 Mo')).toBeVisible()
    await expect(boite(e).getByRole('option').first()).toContainText('claymore.vmt')
    await oui(e).click()
    await expect(boite(e)).toHaveCount(0)
    expect((await reponses(e)).map((r) => r[1])).toEqual([true])
    await expect(e.etat).toHaveText("Publié à l'instant.")
    await expect(
      e.page.getByRole('heading', { name: e.dit('repos.publies', { n: 9 }) }),
    ).toBeVisible()
  })

  test('refuser ne fait rien partir', async ({ e }) => {
    await e.ouvrir('assistant')
    await non(e).click()
    await expect(boite(e)).toHaveCount(0)
    expect((await reponses(e)).map((r) => r[1])).toEqual([false])
    expect(await e.appels('publier')).toHaveLength(0)
  })

  test('l’accord attend une seconde, et un clic parti avant ne la ferme pas', async ({ e }) => {
    const { page } = e
    await page.addInitScript(() => {
      let vue = 0
      const voir = () => {
        const bouton = document.querySelector<HTMLButtonElement>('.accord:popover-open .plein')
        if (bouton && !vue) vue = performance.now()
        if (bouton && !bouton.disabled)
          return void Object.assign(window, { delai: performance.now() - vue })
        requestAnimationFrame(voir)
      }
      requestAnimationFrame(voir)
    })
    await e.ouvrir('assistant', 1)
    await expect(boite(e)).toBeVisible()
    await page.mouse.click(8, 500)
    await expect(boite(e)).toBeVisible()
    await expect(oui(e)).toBeEnabled()
    const delai = await page.evaluate(() => (window as unknown as { delai: number }).delai)
    expect(delai).toBeGreaterThan(950)
    expect(delai).toBeLessThan(2500)
    await expect(boite(e)).toBeVisible()
  })

  test('ne prend pas le clavier : on continue d’écrire sa note', async ({ e }) => {
    const { page } = e
    await e.ouvrir('assistant', 2)
    await e.note.fill('')
    await e.note.pressSequentially('Ma note, écrite', { delay: 60 })
    await expect(boite(e)).toBeVisible()
    await expect(oui(e)).toBeEnabled()
    await e.note.pressSequentially(' pendant ce temps', { delay: 20 })
    await page.keyboard.press('Enter')
    await page.keyboard.press('Control+Enter')
    await expect(e.note).toBeFocused()
    await expect(e.note).toHaveValue('Ma note, écrite pendant ce temps\n')
    expect(await reponses(e)).toHaveLength(0)
    expect(await e.appels('publier')).toHaveLength(0)
  })

  test('Entrée ne donne jamais l’accord, même sur le bouton. Espace, oui', async ({ e }) => {
    await e.ouvrir('assistant')
    await expect(oui(e)).toBeEnabled()
    await oui(e).focus()
    await e.page.keyboard.press('Enter')
    await e.page.waitForTimeout(200)
    expect(await reponses(e)).toHaveLength(0)
    await e.page.keyboard.press('Space')
    await expect(boite(e)).toHaveCount(0)
    expect((await reponses(e)).map((r) => r[1])).toEqual([true])
  })

  for (const [quoi, geste] of [
    ['Échap', (e: Ecran) => e.page.keyboard.press('Escape')],
    ['un clic à côté', (e: Ecran) => e.page.mouse.click(8, 500)],
  ] as const)
    test(`${quoi} ferme sans répondre, la bande y ramène`, async ({ e }) => {
      await e.ouvrir('assistant')
      await expect(oui(e)).toBeEnabled()
      await geste(e)
      await expect(boite(e)).toHaveCount(0)
      await expect(bande(e)).toHaveText(/«.Mon assistant.» attend ta réponse\./)
      expect(await reponses(e)).toHaveLength(0)
      await e.bouton('assistant.voir').click()
      await expect(boite(e)).toBeVisible()
      await expect(oui(e)).toBeDisabled()
      await expect(oui(e)).toBeEnabled()
    })

  test('la suivante arrive au même endroit : un double clic n’en accepte qu’une', async ({ e }) => {
    await e.ouvrir('assistant-file', 12)
    await expect(oui(e)).toBeEnabled()
    await oui(e).dblclick()
    await expect(boite(e).getByRole('heading')).toHaveText(/télécharger la version en ligne/)
    expect(await reponses(e)).toHaveLength(1)
    await expect(oui(e, 'telecharger')).toBeEnabled()
    await oui(e, 'telecharger').click()
    await expect(boite(e).getByRole('heading')).toHaveText(/publier 1 fichier/)
  })

  test('sans réponse, elle s’en va', async ({ e }) => {
    await e.ouvrir('assistant-expire')
    await expect(boite(e)).toBeVisible()
    await expect(boite(e)).toHaveCount(0, { timeout: 6000 })
    expect(await reponses(e)).toHaveLength(0)
    expect(await e.appels('publier')).toHaveLength(0)
  })

  test('jamais par-dessus une autre boîte', async ({ e }) => {
    await e.ouvrir('assistant', 2)
    await e.bouton('gauche.reglages').click()
    await expect(e.boite.getByText(e.dit('assistant.derriere'))).toBeVisible()
    await expect(boite(e)).toHaveCount(0)
    await e.dansLaBoite('commun.fermer').click()
    await expect(boite(e)).toBeVisible()
  })

  test('un gros retrait se dit, et se voit en premier', async ({ e }) => {
    await e.ouvrir('assistant-retraits')
    await expect(boite(e).getByRole('heading')).toHaveText(/publier 33 changements/)
    await expect(boite(e).getByText(/^24 fichiers seront retirés du Workshop\./)).toBeVisible()
    await expect(boite(e).getByRole('option').first()).toContainText('lame_1.vtf')
  })

  test('ce que l’on avait décoché se dit, et se lit d’abord', async ({ e }) => {
    await e.ouvrir('assistant-decoches')
    const vu = boite(e)
    await expect(
      vu.getByText("L'assistant a recoché 2 fichiers que tu avais décochés."),
    ).toBeVisible()
    await expect(vu.locator('.fichiers b')).toHaveText([
      e.dit('assistant.groupe.recoches'),
      e.dit('assistant.groupe.reste'),
    ])
    await expect(vu.getByRole('option').first()).toContainText('.wav')
  })

  test('un gros retrait nomme aussi ce que l’on avait décoché', async ({ e }) => {
    await e.ouvrir('assistant-retraits-decoches')
    const vu = boite(e)
    await expect(vu.locator('.attention p')).toHaveText([
      /^24 fichiers seront retirés du Workshop\./,
      "L'assistant a recoché 1 fichier que tu avais décoché.",
    ])
    await expect(vu.locator('.fichiers b').first()).toHaveText(e.dit('assistant.groupe.recoches'))
    await expect(vu.getByRole('option').first()).toContainText('lame_24.vtf')
  })

  test('un téléchargement qui efface beaucoup le dit', async ({ e }) => {
    await e.ouvrir('assistant-effacements')
    const vu = boite(e)
    await expect(vu.getByText(/fichiers de ton dossier seront effacés/)).toBeVisible()
    await expect(vu.getByText(/anciens fichiers sont gardés/)).toBeVisible()
    await expect(vu.getByRole('option').first()).toContainText('boucle_1.wav')
  })

  test('retirer des doublons : où ils sont ailleurs, et rien en ligne', async ({ e }) => {
    await e.ouvrir('assistant-doublons')
    const vu = boite(e)
    await expect(vu.getByRole('heading')).toHaveText(/retirer \d+ doublons du dossier de «.Armes.»/)
    await expect(vu.getByText(/Rien ne change en ligne\./)).toBeVisible()
    await expect(vu.locator('.fichiers b').first()).toHaveText(e.dit('doublons.genre.copie'))
    await expect(vu.getByRole('option').first()).toContainText(/Dans «.Map rp_harbor.»/)
    await expect(vu.getByText(/fichiers sont gardés/)).toBeVisible()
    await oui(e, 'retirer_doublons').click()
    await expect(vu).toHaveCount(0)
    await expect(e.fichier('affiche.vtf')).toHaveCount(0)
  })

  test('cocher à sa place se voit tout de suite dans la liste', async ({ e }) => {
    await e.ouvrir('assistant-cocher')
    const son = e.fichier('parade_1')
    await expect(son).toHaveAttribute('aria-checked', 'false')
    await oui(e, 'cocher').click()
    await expect(son).toHaveAttribute('aria-checked', 'true')
    await expect(e.bouton('agir.publier', { n: 9 })).toBeVisible()
  })

  test('changer la page : avant, après', async ({ e }) => {
    await e.ouvrir('assistant-details')
    await expect(boite(e).getByRole('row')).toHaveText([
      /Avant\s*Après/,
      /Titre\s*Armes\s*Armes et claymore/,
      /Étiquettes\s*Contenu de serveur\s*Arme et Roleplay/,
      /Qui peut le voir.\?\s*Seulement avec le lien\s*Tout le monde/,
    ])
    await oui(e, 'modifier_fiche').click()
    await e.onglet('fiche').click()
    await expect(e.page.getByLabel(e.dit('fiche.titre'), { exact: true })).toHaveValue(
      'Armes et claymore',
    )
  })

  test('choisir entre deux versions : les deux côtés sont nommés', async ({ e }) => {
    await e.ouvrir('assistant-resoudre')
    await expect(boite(e).getByText(e.dit('assistant.toujours.choix'))).toBeVisible()
    for (const groupe of ['pris', 'gardes', 'autres'])
      await expect(boite(e).getByText(e.dit(`assistant.groupe.${groupe}`))).toBeVisible()
    await expect(boite(e).getByText(/anciens fichiers sont gardés/)).toBeVisible()
  })

  test('créer un Content dit où, et qui le verra', async ({ e }) => {
    await e.ouvrir('assistant-creer')
    await expect(boite(e).getByText('D:\\contents\\Château')).toBeVisible()
    await expect(boite(e).getByText('Seulement avec le lien')).toBeVisible()
    await oui(e, 'creer').click()
    await expect(e.content('Château')).toBeVisible()
  })

  test('les textes des autres restent du texte', async ({ e }) => {
    await e.ouvrir('assistant-piege')
    const vu = boite(e)
    await expect(vu).toBeVisible()
    await expect(vu.locator('img[src="x"], script, .fichiers b')).toHaveCount(0)
    const titre = (await vu.getByRole('heading').textContent())!
    expect(titre.match(/[«»]/g)).toEqual(['«', '»'])
    expect(titre).not.toMatch(/[\u202e\n]/)
    expect(await vu.locator('.fichiers').textContent()).not.toMatch(/\u202e/)
    await expect(oui(e)).toBeInViewport()
  })

  test('10 000 fichiers se lisent tous', async ({ e }) => {
    await e.ouvrir('assistant-enorme')
    await expect(boite(e).getByRole('option').first()).toHaveAttribute('aria-setsize', '10000')
    expect(await boite(e).getByRole('option').count()).toBeLessThan(60)
    await boite(e).getByRole('listbox').focus()
    await e.page.keyboard.press('End')
    await expect(boite(e).getByRole('option').last()).toHaveAttribute('aria-posinset', '10000')
  })
})
