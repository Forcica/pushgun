import { expect, test } from './base.ts'
import { emettre, fauxTauri, type Fausse } from './faux-tauri.ts'
import { ecran, PORT } from './outils.ts'

const ICI = `http://localhost:${PORT + 1}`
test.use({ baseURL: ICI })

test('le paquet final parle à Tauri et se passe du réseau', async ({ page }) => {
  const erreurs: string[] = []
  const dehors: string[] = []
  page.on('pageerror', (erreur) => erreurs.push(erreur.message))
  page.on('console', (m) => m.type() === 'error' && erreurs.push(m.text()))
  page.on('request', (r) => {
    if (![ICI, 'data:', 'blob:'].some((debut) => r.url().startsWith(debut))) dehors.push(r.url())
  })
  await page.addInitScript(fauxTauri, false)

  const e = ecran(page)
  await page.goto('/')
  await expect(page).toHaveTitle('Essai')
  await expect(page.locator('html')).toHaveAttribute('lang', 'fr')
  await expect(e.contents.getByRole('option')).toHaveCount(2)

  await e.content('Essai 2').click()
  await expect(e.note).toHaveValue('Ajoute a.vtf.')
  await expect(page.getByRole('tab')).toHaveCount(4)
  await e.bouton('agir.publier', { n: 1 }).click()
  await expect(page.getByText(/120.Mo/)).toBeVisible()
  await expect(e.bouton('agir.reessayer')).toBeVisible()

  await emettre(page, 'content', {
    id: '1',
    nom: 'Essai 1',
    titreWorkshop: 'Essai 1',
    dossier: 'D:\\x\\1',
    dossierNom: 'Essai 1',
    modifieIci: null,
    vignettes: [],
    image: null,
    etat: 'a_recuperer',
    aPublier: 0,
    decoches: 0,
    aRecuperer: 6,
    conflits: 0,
    aTelecharger: 0,
    baseVersion: 4,
    versionEnLigne: 5,
    auteur: 'Léo',
    date: 1_798_000_000,
    horsOutil: false,
    taille: 1e9,
    fichiers: 1,
    peutPublier: true,
    erreur: null,
  })
  await expect(e.content('Essai 1')).toHaveAccessibleName(/6 fichiers à télécharger/)
  await emettre(page, 'steam', { connecte: false, nom: null, steamId: null, raison: 'hors_ligne' })
  await expect(page.getByText(e.dit('bande.steam_hors_ligne'))).toBeVisible()
  await emettre(page, 'steam', { connecte: true, nom: 'Camille', steamId: '1', raison: null })
  await emettre(page, 'montrer_envois', null)
  await expect(e.titre).toHaveText('Essai 2')
  await emettre(page, 'tache', {
    cle: 1,
    id: '2',
    sens: 'publier',
    prete: true,
    phase: 'fini',
    fait: 1,
    total: 1,
    annulable: false,
    version: 5,
    envoyes: 1,
    dureeMs: 1,
    essai: 1,
    erreur: null,
  })
  await e.deplier()
  await e.content('Essai 1').click()
  await expect(page.getByRole('tab')).toHaveCount(4)
  await e.content('Essai 2').click()

  await e.bouton('entete.dossier').click()
  await e.bouton('entete.workshop').click()
  await e.bouton('gauche.reglages').click()
  await e.dansLaBoite('reglages.journal').click()
  await e.boite.getByLabel('Langue').selectOption('en')
  await expect(page.locator('html')).toHaveAttribute('lang', 'en')
  await page.keyboard.press('Escape')

  const barre = page.locator('header').first()
  await barre.click({ position: { x: 500, y: 14 } })
  await barre.dblclick({ position: { x: 500, y: 14 } })
  await page.getByRole('button', { name: 'Minimize' }).click()
  await page.getByRole('button', { name: 'Close' }).click()
  const commandes = await page.evaluate(() => (window as unknown as Fausse).commandes)
  for (const nom of [
    'demarrage',
    'lister_contents',
    'lister_taches',
    'verifier',
    'proposer_liens',
    'changements',
    'controler',
    'publier',
    'vignettes',
    'ecrire_reglages',
    'ouvrir_dossier',
    'ouvrir_page',
    'ouvrir_journal',
    'plugin:window|start_dragging',
    'plugin:window|toggle_maximize',
    'plugin:window|minimize',
    'quitter',
  ])
    expect(commandes).toContain(nom)
  expect(erreurs).toEqual([])
  expect(dehors).toEqual([])
})

test('les doublons du paquet final : un lien, un doublon, retiré, cherché de nouveau', async ({
  page,
}) => {
  await page.addInitScript(fauxTauri, false)
  const e = ecran(page)
  await page.goto('/')
  await e.content('Essai 2').click()
  await e.onglet('doublons').click()
  await page.getByLabel(e.dit('doublons.lien')).fill('https://steamcommunity.com/x/?id=7')
  await e.bouton('doublons.chercher').click()
  await expect(page.locator('.milieu').getByText('Ma collection')).toBeVisible()
  await expect(e.enDouble('a.vtf')).toContainText(/Dans «.Textures.»/)
  await e.bouton('doublons.retirer', { n: 1 }).click()
  await expect(page.getByText(e.dit('doublons.fait.dossier', { n: 1 })).first()).toBeVisible()
  await expect(e.enDouble('a.vtf')).toHaveCount(0)
  await e.bouton('doublons.relire').click()
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as unknown as Fausse).recus.filter((r) =>
          /doublons|collection/.test(`${r.commande}`),
        ),
      ),
    )
    .toEqual(
      expect.arrayContaining([
        { commande: 'doublons', id: '2' },
        { commande: 'regler_collection', id: '2', lien: 'https://steamcommunity.com/x/?id=7' },
        { commande: 'retirer_doublons', id: '2', chemins: ['materials/a.vtf'] },
        { commande: 'chercher_doublons', id: '2', telecharger: false },
      ]),
    )
})

test('le paquet final dessine l’image d’un nouveau Content, et envoie celle qu’il montre', async ({
  page,
}) => {
  const erreurs: string[] = []
  page.on('console', (m) => m.type() === 'error' && erreurs.push(m.text()))
  await page.addInitScript(fauxTauri, false)
  const e = ecran(page)
  await page.goto('/')
  await expect(e.contents.getByRole('option')).toHaveCount(2)
  const montreeLe = await page.evaluate(() => Date.now())
  await emettre(page, 'assistant', {
    niveau: 'demander',
    contents: [],
    connectes: [{ cle: 1, nom: 'Mon assistant', version: null, depuis: 1_798_000_000 }],
    demande: {
      cle: 7,
      id: null,
      nom: 'Vieux port',
      image: null,
      assistant: 'Mon assistant',
      toujours: 'creation',
      montreeLe,
      expireLe: montreeLe + 600_000,
      action: {
        genre: 'creer',
        dossier: 'D:\\x\\Vieux port',
        visibilite: 'non_liste',
        note: '',
        fichiers: 3,
        taille: 5000,
      },
    },
    enAttente: 0,
  })
  const image = page.locator('.accord .cadre img')
  await expect(image).toBeVisible()
  await expect.poll(() => image.evaluate((x: HTMLImageElement) => x.naturalWidth)).toBe(512)
  const montree = await image.getAttribute('src')
  await page
    .locator('.accord')
    .getByRole('button', { name: e.dit('assistant.oui.creer') })
    .click()
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as unknown as Fausse).recus.filter((r) => r.commande === 'repondre_assistant'),
      ),
    )
    .toEqual([{ commande: 'repondre_assistant', cle: 7, accord: true, imageDessinee: montree }])
  expect(erreurs).toEqual([])
})

test('la première lecture des dossiers se voit tout de suite', async ({ page }) => {
  await page.addInitScript(fauxTauri, true)
  const e = ecran(page)
  await page.goto('/')
  await e.bouton('premier.utiliser', { n: 1 }).click()
  const barre = page.getByRole('progressbar')
  await expect(e.titre).toHaveText(e.dit('lecture.titre'))
  await expect(barre).not.toHaveAttribute('aria-valuenow')
  await emettre(page, 'avancement_dossiers', { fait: 7, total: 29, dossier: 'armes_2024' })
  await expect(barre).toHaveAttribute('aria-valuenow', '24')
  await expect(page.getByText('armes_2024')).toBeVisible()
  await expect(page.getByText('8 sur 29')).toBeVisible()
  await emettre(page, 'avancement_dossiers', { fait: 29, total: 29, dossier: null })
  await expect(barre).toHaveAccessibleName(e.dit('lecture.pages_workshop'))
  await expect(barre).not.toHaveAttribute('aria-valuenow')
})

test('un assistant demande, l’utilisateur répond', async ({ page }) => {
  await page.addInitScript(fauxTauri, false)
  const e = ecran(page)
  await page.goto('/')
  await expect(e.contents.getByRole('option')).toHaveCount(2)
  await expect(page.locator('.bande')).toHaveCount(0)
  const montreeLe = await page.evaluate(() => Date.now())
  const etat = {
    niveau: 'demander',
    contents: [],
    connectes: [{ cle: 1, nom: 'Un client', version: '1.0', depuis: 1_798_000_000 }],
    demande: {
      cle: 4,
      assistant: 'Un client',
      montreeLe,
      expireLe: montreeLe + 300_000,
      id: '2',
      nom: 'Essai 2',
      image: null,
      toujours: null,
      action: { genre: 'choisir', coche: false, fichiers: [] },
    },
    enAttente: 0,
  }
  await emettre(page, 'assistant', etat)
  const accord = page.getByRole('dialog', { name: /«.Essai 2.»/ })
  await accord.getByRole('button', { name: e.dit('assistant.oui.decocher') }).click()
  await emettre(page, 'assistant', { ...etat, demande: null })
  await expect(accord).toHaveCount(0)
  await expect(page.locator('.bande')).toHaveText(/«.Un client.» est connecté/)
  await e.bouton('assistant.couper').click()
  const commandes = await page.evaluate(() => (window as unknown as Fausse).commandes)
  for (const nom of ['lire_assistant', 'repondre_assistant', 'couper_assistant'])
    expect(commandes).toContain(nom)
})

test('une mise à jour se propose, et s’installe d’un clic', async ({ page }) => {
  await page.addInitScript(fauxTauri, false)
  const e = ecran(page)
  await page.goto('/')
  await expect(e.contents.getByRole('option')).toHaveCount(2)
  await expect(page.locator('[data-maj]')).toHaveCount(0)
  const etat = {
    phase: 'disponible',
    portable: true,
    version: '9.1.0',
    notes: '<b>Plus rapide.</b>\r\nPlus court.',
    date: 1_798_000_000,
    fait: 0,
    total: null,
    verifieLe: 1_798_000_000,
    faite: null,
    ratee: null,
  }
  await emettre(page, 'mise_a_jour', etat)
  const ligne = page.locator('[data-maj]')
  await expect(ligne).toContainText('Essai 9.1.0 est disponible.')
  await ligne.getByRole('button', { name: e.dit('maj.nouveautes') }).click()
  await expect(e.boite.locator('.copiable')).toHaveText('<b>Plus rapide.</b>\nPlus court.')
  await e.dansLaBoite('commun.fermer').click()
  await ligne.getByRole('button', { name: e.dit('maj.installer') }).click()
  await emettre(page, 'mise_a_jour', { ...etat, phase: 'telechargement', fait: 5e6, total: 2e7 })
  await expect(ligne.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '25')
  await emettre(page, 'mise_a_jour', { ...etat, phase: 'installation', fait: 2e7, total: 2e7 })
  await expect(ligne).toContainText('Essai va se rouvrir.')
  const commandes = await page.evaluate(() => (window as unknown as Fausse).commandes)
  expect(commandes.filter((nom) => nom.includes('mise_a_jour'))).toEqual([
    'lire_mise_a_jour',
    'installer_mise_a_jour',
  ])
})
