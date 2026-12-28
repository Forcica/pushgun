import { readFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import { IntlMessageFormat } from 'intl-messageformat'

export type LangueDEssai = 'fr' | 'en' | 'longue'
type Arbre = { [cle: string]: string | Arbre }

const lire = (langue: string, fichier: string) =>
  JSON.parse(
    readFileSync(new URL(`../../langues/${langue}/${fichier}.json`, import.meta.url), 'utf8'),
  ) as Arbre

const NOMS = {
  fr: {
    armes: 'Armes',
    map: 'Map rp_harbor',
    sons: 'Sons',
    vehicules: 'Véhicules',
    enseignes: 'Enseignes',
    ancienne: 'Ancienne map',
    chateau: 'Château',
  },
  en: {
    armes: 'Weapons',
    map: 'Map rp_harbor',
    sons: 'Sounds',
    vehicules: 'Vehicles',
    enseignes: 'Neon signs',
    ancienne: 'Old map',
    chateau: 'Castle',
  },
}
export type Nom = keyof typeof NOMS.fr

interface Appel {
  nom: string
  arguments: unknown[]
}

export const PORT = Number(process.env.PORT ?? 4173)

export async function fixerLHeure(page: Page, heures = 15) {
  const decalage = new Date().setHours(heures, 0, 0, 0) - Date.now()
  await page.addInitScript((ecart) => {
    const maintenant = Date.now
    window.Date = new Proxy(Date, {
      construct: (vraie, valeurs: [number]) =>
        valeurs.length ? new vraie(...valeurs) : new vraie(maintenant() + ecart),
      get: (vraie, nom) =>
        nom === 'now' ? () => maintenant() + ecart : (Reflect.get(vraie, nom) as unknown),
    })
  }, decalage)
}

export function ecran(page: Page, langue: LangueDEssai = 'fr') {
  const code = langue === 'en' ? 'en' : 'fr'
  const fichiers = [lire(code, 'interface'), lire(code, 'moteur')]

  function dit(cle: string, valeurs: Record<string, string | number> = {}): string {
    const chercher = (phrases: Arbre) =>
      cle
        .split('.')
        .reduce<string | Arbre | undefined>((a, k) => (a as Arbre | undefined)?.[k], phrases)
    const phrase = fichiers.map(chercher).find((p) => typeof p === 'string')
    if (typeof phrase !== 'string') throw new Error(`Phrase inconnue : ${cle}`)
    return String(new IntlMessageFormat(phrase, code).format(valeurs))
  }
  const nom = (cle: Nom) => NOMS[code][cle]
  const dansLaBoite = page.getByRole('dialog')

  const e = {
    page,
    langue,
    dit,
    nom,
    async ouvrir(scene: string, vitesse = 6) {
      await page.goto(`/?scene=${scene}&vitesse=${vitesse}&langue=${langue}`)
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
      if (scene.startsWith('assistant')) return
      const armes = e.content(nom('armes'))
      if (await armes.count()) await armes.click()
    },
    bouton: (cle: string, valeurs?: Record<string, string | number>) =>
      page.getByRole('button', { name: dit(cle, valeurs) }),
    boite: dansLaBoite,
    dansLaBoite: (cle: string, valeurs?: Record<string, string | number>) =>
      dansLaBoite.getByRole('button', { name: dit(cle, valeurs) }),
    contents: page.getByRole('navigation').getByRole('listbox'),
    content: (n: string) =>
      page
        .getByRole('navigation')
        .getByRole('option')
        .filter({ has: page.locator('.noms b', { hasText: new RegExp(`^${n}$`) }) }),
    tout: page.getByRole('navigation').locator('.pied .bouton'),
    principal: page.locator('[data-principal]'),
    geste: page.locator('[data-principal] > span'),
    async deplier() {
      const { contents } = e
      for (const groupe of ['jour', 'loin']) {
        await contents.evaluate((n) => (n.scrollTop = n.scrollHeight))
        await page.waitForTimeout(60)
        const pli = page.locator(`.pli[data-groupe=${groupe}][data-ouvert=false]`)
        if (await pli.count()) await pli.click()
      }
      await contents.evaluate((n) => (n.scrollTop = 0))
    },
    async verifierDeNouveau() {
      await expect(e.bouton('gauche.verifier')).not.toHaveAttribute('aria-busy')
      await page.keyboard.press('F5')
    },
    async plus(choix: 'nouveau' | 'prendre') {
      await e.bouton('gauche.ajouter').click()
      await page.getByRole('menuitem', { name: dit(`gauche.${choix}`) }).click()
    },
    async aller(n: string) {
      await page.getByLabel(dit('gauche.rechercher_content')).fill(n)
      await e.content(n).click()
      await expect(e.titre).toHaveText(n)
    },
    titre: page.getByRole('heading', { level: 1 }),
    enTete: page.locator('header', { has: page.getByRole('heading', { level: 1 }) }),
    etat: page.locator('header p'),
    fichiers: page.getByRole('listbox', { name: dit('milieu.changements') }),
    fichier: (n: string) =>
      page
        .getByRole('listbox', { name: dit('milieu.changements') })
        .getByRole('option')
        .filter({ hasText: n }),
    onglet: (n: 'changements' | 'historique' | 'fiche' | 'doublons') =>
      page.getByRole('tab', { name: dit(`milieu.${n}`) }),
    enDouble: (n: string) =>
      page
        .getByRole('listbox', { name: dit('milieu.doublons') })
        .getByRole('option')
        .filter({ hasText: n }),
    collection: 'https://steamcommunity.com/sharedfiles/filedetails/?id=9200100000',
    nomDeLaCollection: code === 'fr' ? 'Serveur du vieux port' : 'Old harbour server',
    note: page.getByRole('textbox', { name: dit('agir.note'), exact: langue !== 'longue' }),
    appels: (commande: string): Promise<unknown[][]> =>
      page.evaluate(
        (n) =>
          (window as unknown as { essai: { appels: Appel[] } }).essai.appels
            .filter((a) => a.nom === n)
            .map((a) => a.arguments),
        commande,
      ),
    async appel(commande: string): Promise<unknown[]> {
      await expect.poll(() => e.appels(commande)).not.toHaveLength(0)
      return (await e.appels(commande))[0]!
    },
    prendraImage: (image: string) =>
      page.evaluate((i) => {
        ;(window as unknown as { essai: { image: string } }).essai.image = i
      }, image),
    choisira: (dossier: string) =>
      page.evaluate((d) => {
        ;(window as unknown as { essai: { dossier: string } }).essai.dossier = d
      }, dossier),
  }
  return e
}
export type Ecran = ReturnType<typeof ecran>
