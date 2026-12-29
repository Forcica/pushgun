import type { Locator } from '@playwright/test'
import { expect, test } from './base.ts'
import { ecran, type Ecran } from './outils.ts'

const DELAI = 300

interface Signe {
  ms: number
  quoi: string
}

function guetter() {
  const montre = (e: Element) => {
    const boite = document.querySelector('dialog[open]')
    if (boite && !boite.contains(e)) return false
    if (!e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false
    const cadre = e.getBoundingClientRect()
    if (!cadre.width || cadre.bottom <= 0 || cadre.top >= innerHeight) return false
    if (e.hasAttribute('aria-busy') && getComputedStyle(e, '::after').opacity === '0') return false
    return e.getAnimations({ subtree: true }).some((a) => a.playState === 'running')
  }
  const signes = () =>
    [...document.querySelectorAll('.marche, .fleche-qui-passe, [aria-busy]')].filter(montre)
  const suite = window as unknown as { signe: Promise<Signe> }
  suite.signe = new Promise((rendre) => {
    const partir = () => {
      const debut = performance.now()
      const avant = new Set(signes())
      const voir = () => {
        const neuf = signes().find((e) => !avant.has(e))
        if (!neuf) return void requestAnimationFrame(voir)
        const quoi = neuf.getAttribute('aria-label') ?? neuf.textContent?.trim() ?? ''
        rendre({ ms: Math.round(performance.now() - debut), quoi })
      }
      voir()
    }
    addEventListener('click', partir, { capture: true, once: true })
    addEventListener('change', partir, { capture: true, once: true })
  })
}
async function signeApres(e: Ecran, geste: () => Promise<unknown>): Promise<Signe | null> {
  await e.page.evaluate(guetter)
  await geste()
  return e.page.evaluate(() =>
    Promise.race([
      (window as unknown as { signe: Promise<Signe> }).signe,
      new Promise<null>((suite) => setTimeout(() => suite(null), 2500)),
    ]),
  )
}

interface Action {
  quoi: string
  scene?: string
  avant?: (e: Ecran) => Promise<unknown>
  clic: (e: Ecran) => Locator
  geste?: (e: Ecran) => Promise<unknown>
}
const auRepos = (e: Ecran) =>
  expect(e.bouton('gauche.verifier')).not.toHaveAttribute('aria-busy', { timeout: 20_000 })
const reglages = (e: Ecran) => e.bouton('gauche.reglages').click()
const webhook = async (e: Ecran) => {
  await reglages(e)
  await e.dansLaBoite('discord.ajouter').click()
}
const chercher = (e: Ecran, nom: string) =>
  e.page.getByLabel(e.dit('gauche.rechercher_content')).fill(nom)
const boutonDeLEnTete = (cle: string) => (e: Ecran) =>
  e.enTete.getByRole('button', { name: e.dit(cle) })

const ACTIONS: Action[] = [
  { quoi: 'utiliser les dossiers trouvés', scene: 'lent', clic: (e) => e.principal },
  {
    quoi: 'choisir un autre dossier',
    scene: 'lent',
    clic: (e) => e.bouton('premier.autre'),
  },
  {
    quoi: 'commencer sans dossier',
    scene: 'lent-sans-dossier',
    clic: (e) => e.bouton('premier.sans_dossier'),
  },
  {
    quoi: 'ouvrir Steam la première fois',
    scene: 'lent-sans-steam',
    clic: (e) => e.bouton('bande.ouvrir_steam'),
  },
  {
    quoi: 'actualiser',
    avant: (e) => auRepos(e),
    clic: (e) => e.bouton('gauche.verifier'),
  },
  {
    quoi: 'mettre l’outil à jour',
    scene: 'lent-maj',
    clic: (e) => e.bouton('maj.installer'),
  },
  {
    quoi: 'chercher une mise à jour',
    scene: 'lent-maj-a-jour',
    avant: (e) => reglages(e),
    clic: (e) => e.dansLaBoite('maj.chercher'),
  },
  {
    quoi: 'la page de l’outil',
    scene: 'lent-maj-ratee',
    clic: (e) => e.bouton('maj.page'),
  },
  { quoi: 'choisir un Content', clic: (e) => e.content(e.nom('vehicules')) },
  {
    quoi: 'choisir un Content pas sur ce PC',
    avant: (e) => chercher(e, e.nom('ancienne')),
    clic: (e) => e.content(e.nom('ancienne')),
  },
  { quoi: 'ouvrir Historique', clic: (e) => e.onglet('historique') },
  { quoi: 'ouvrir Détails', clic: (e) => e.onglet('fiche') },
  {
    quoi: 'ouvrir un fichier',
    avant: (e) => e.page.locator('.droite img').first().waitFor({ timeout: 15_000 }),
    clic: (e) => e.fichier('parade_1'),
  },
  { quoi: 'le dossier, dans l’en-tête', clic: boutonDeLEnTete('entete.dossier') },
  { quoi: 'la page, dans l’en-tête', clic: boutonDeLEnTete('entete.workshop') },
  {
    quoi: 'publier',
    avant: (e) => e.fichier('lames.vtf').waitFor(),
    clic: (e) => e.bouton('agir.publier', { n: 9 }),
  },
  {
    quoi: 'tout publier et télécharger',
    avant: (e) => e.tout.click(),
    clic: (e) => e.dansLaBoite('tout.lancer'),
  },
  {
    quoi: 'télécharger dans un dossier',
    avant: (e) => e.aller(e.nom('ancienne')),
    clic: (e) => e.bouton('agir.telecharger_dans'),
  },
  {
    quoi: '« J’ai déjà son dossier »',
    avant: (e) => e.aller(e.nom('ancienne')),
    clic: (e) => e.bouton('agir.deja_son_dossier'),
  },
  {
    quoi: 'enregistrer les détails',
    avant: async (e) => {
      await e.onglet('fiche').click()
      await e.page.getByLabel(e.dit('fiche.titre'), { exact: true }).fill('Armes neuves')
    },
    clic: (e) => e.bouton('fiche.enregistrer'),
  },
  {
    quoi: 'lire le dossier d’un nouveau Content',
    avant: (e) => e.plus('nouveau'),
    clic: (e) => e.dansLaBoite('commun.parcourir'),
  },
  {
    quoi: 'publier un nouveau Content',
    avant: async (e) => {
      await e.plus('nouveau')
      await e.dansLaBoite('commun.parcourir').click()
      await expect(e.dansLaBoite('ajouter.publier')).toBeEnabled({ timeout: 15_000 })
    },
    clic: (e) => e.dansLaBoite('ajouter.publier'),
  },
  {
    quoi: 'ajouter plusieurs Contents',
    avant: async (e) => {
      await e.plus('nouveau')
      await e.choisira('D:\\autres')
      await e.dansLaBoite('commun.parcourir').click()
      await expect(e.dansLaBoite('ajouter.ajouter', { n: 3 })).toBeEnabled({ timeout: 15_000 })
    },
    clic: (e) => e.dansLaBoite('ajouter.ajouter', { n: 3 }),
  },
  {
    quoi: 'relier un dossier à un Content de la liste Steam',
    avant: async (e) => {
      await e.content(e.nom('chateau')).click({ timeout: 20_000 })
      await e.bouton('agir.deja_en_ligne').click()
      await e.boite.getByRole('option').first().click()
    },
    clic: (e) => e.dansLaBoite('quel.choisir'),
  },
  {
    quoi: 'ignorer un dossier',
    avant: async (e) => {
      await e.content(e.nom('chateau')).click({ timeout: 20_000 })
      await e.bouton('agir.deja_en_ligne').click()
    },
    clic: (e) => e.dansLaBoite('quel.ignorer'),
  },
  {
    quoi: 'réglages : ajouter un dossier',
    avant: reglages,
    clic: (e) => e.dansLaBoite('reglages.ajouter_dossier'),
  },
  {
    quoi: 'réglages : ouvrir les anciens fichiers',
    avant: reglages,
    clic: (e) => e.dansLaBoite('reglages.voir_sauvegardes'),
  },
  {
    quoi: 'réglages : le rapport technique',
    avant: reglages,
    clic: (e) => e.dansLaBoite('reglages.journal'),
  },
  {
    quoi: 'webhook : où trouver son adresse',
    avant: webhook,
    clic: (e) => e.dansLaBoite('discord.aide'),
  },
  {
    quoi: 'réglages : changer les droits d’un assistant',
    avant: async (e) => {
      await reglages(e)
      await e.dansLaBoite('assistant.regler').click()
    },
    clic: (e) => e.boite.locator('[value=regarder]'),
  },
  {
    quoi: 'réglages : copier la configuration d’un assistant',
    avant: async (e) => {
      await reglages(e)
      await e.dansLaBoite('assistant.regler').click()
    },
    clic: (e) => e.dansLaBoite('assistant.copier'),
  },
  {
    quoi: 'webhook : l’enregistrer',
    avant: async (e) => {
      await webhook(e)
      await e.boite
        .getByLabel(e.dit('discord.adresse'))
        .fill('https://discord.com/api/webhooks/1/a')
    },
    clic: (e) => e.dansLaBoite('discord.enregistrer'),
  },
]

test.describe('chaque clic se voit en moins de 0,3 s', () => {
  for (const { quoi, scene = 'lent-ouvert', avant, clic, geste } of ACTIONS)
    test(quoi, async ({ page }) => {
      const e = ecran(page)
      await e.ouvrir(scene, 1)
      await avant?.(e)
      await expect(clic(e)).toBeEnabled()
      const signe = await signeApres(e, () => (geste ? geste(e) : clic(e).click()))
      expect(signe, 'aucun signe').not.toBeNull()
      expect(signe!.ms, signe!.quoi).toBeLessThan(DELAI)
    })

  test('avant même la première page', async ({ page }) => {
    await page.goto('/?scene=lent-ouvert&langue=fr')
    await expect(page.locator('.ouverture')).toBeVisible()
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
    await expect(page.locator('.ouverture')).toHaveCount(0)
  })
})

test.describe('la première lecture des dossiers', () => {
  test('dit le dossier, combien il en reste, puis ce qu’elle attend', async ({ page }) => {
    const e = ecran(page)
    await e.ouvrir('lent', 2)
    await e.principal.click()
    await expect(e.titre).toHaveText(e.dit('lecture.titre'))
    await expect(e.page.getByText(e.dit('lecture.patience'))).toBeVisible()
    const barre = e.page.getByRole('progressbar')
    await expect(e.page.locator('p.rang')).toHaveText(/^Outils de chantier\s*11 sur 29$/, {
      timeout: 15_000,
    })
    await expect(barre).toHaveAttribute('aria-valuenow', '34')
    await expect(barre).toHaveAccessibleName(e.dit('lecture.pages_workshop'), { timeout: 15_000 })
    await expect(barre).not.toHaveAttribute('aria-valuenow')
    await expect(e.titre).toHaveText('Map rp_harbor', { timeout: 15_000 })
  })

  for (const calme of [false, true])
    test(`rien ne s’arrête de bouger${calme ? ', même sans animations' : ''}`, async ({ page }) => {
      if (calme) await page.emulateMedia({ reducedMotion: 'reduce' })
      const e = ecran(page)
      await e.ouvrir('lent', 5)
      await e.principal.click()
      const arrets = await page.evaluate(
        () =>
          new Promise<number>((rendre) => {
            let arrets = 0
            const voir = () => {
              if (document.querySelector('[role=option]')) return rendre(arrets)
              const bouge = [...document.querySelectorAll('.marche')].some((m) =>
                m.getAnimations({ subtree: true }).some((a) => a.playState === 'running'),
              )
              if (!bouge) arrets++
              requestAnimationFrame(voir)
            }
            requestAnimationFrame(voir)
          }),
      )
      expect(arrets).toBe(0)
    })
})

test.describe('en bas à gauche', () => {
  const place = (e: Ecran) => e.page.getByRole('navigation').getByRole('progressbar')

  test('« Vérification 3 sur 23 », et on arrête tout d’un clic', async ({ page }) => {
    const e = ecran(page)
    await e.ouvrir('lent', 3)
    await e.principal.click()
    await expect(place(e)).toHaveAccessibleName(/^Vérification \d sur 23$/, { timeout: 20_000 })
    await e.page
      .getByRole('navigation')
      .getByRole('button', { name: e.dit('agir.annuler') })
      .click()
    await expect(place(e)).toHaveCount(0)
    expect((await e.appels('annulerTache')).length).toBeGreaterThan(13)
    await expect(e.tout).toBeVisible()
  })

  test('un lot de deux publications', async ({ page }) => {
    const e = ecran(page)
    await e.ouvrir('jour', 2)
    await e.tout.click()
    await e.dansLaBoite('tout.lancer').click()
    await expect(place(e)).toHaveAccessibleName(/^En cours : 1 sur 3$/)
    await expect(place(e)).toHaveCount(0, { timeout: 15_000 })
  })

  test('actualiser dit où il en est, une vérification courte ne bouge rien', async ({ page }) => {
    test.setTimeout(60_000)
    const e = ecran(page)
    await e.ouvrir('lent-ouvert', 1)
    await expect(place(e)).toBeVisible()
    await auRepos(e)
    await expect(place(e)).toHaveCount(0)
    await e.bouton('gauche.verifier').click()
    await expect(place(e)).toHaveAccessibleName(e.dit('avancement.comparer'))
    await expect(place(e)).toHaveAccessibleName(e.dit('avancement.lot.nouveaux'), {
      timeout: 15_000,
    })

    await e.ouvrir('jour', 6)
    await auRepos(e)
    await page.evaluate(() => {
      const vus = window as unknown as { barres: number }
      vus.barres = 0
      new MutationObserver(() => {
        vus.barres += document.querySelectorAll('nav .marche').length
      }).observe(document.body, { childList: true, subtree: true })
    })
    await e.bouton('gauche.verifier').click()
    await page.waitForTimeout(1200)
    expect(await page.evaluate(() => (window as unknown as { barres: number }).barres)).toBe(0)
  })
})

test('la note écrite pendant la lecture n’est pas remplacée', async ({ page }) => {
  const e = ecran(page)
  await e.ouvrir('lent-ouvert', 1)
  await e.tout.click()
  const note = e.boite.getByRole('textbox').last()
  await note.fill('La mienne.')
  await page.waitForTimeout(3500)
  await expect(note).toHaveValue('La mienne.')
})
