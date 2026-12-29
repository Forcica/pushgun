import { productName } from '../../../../src-tauri/tauri.conf.json'
import { langue } from '../langue.svelte'
import type { Moteur, Plateforme } from '../moteur'
import { creerApercu } from './apercus'
import { creerAssistant } from './assistant'
import { annoncer, exigerEcriture, fiche, monde, suivis } from './atelier'
import { LIMITE, MOI, RACINE, changement, chateau, image, parametres, secondes } from './donnees'
import { dossiers } from './dossiers'
import { antiDoublon } from './doublons'
import { Canal, canaux, lent, pause, vitesse } from './echanges'
import { envois } from './envois'
import { PANNES } from './erreurs'
import { calculer, rapportDe, type FicheDemo } from './fiche'
import { creerMiseAJour } from './mise-a-jour'

function allonger(texte: string, cle: string): string {
  const net = texte.replace(/[⟦⟧]/g, '')
  if (cle.startsWith('octets.')) return `⟦${net}⟧`
  const suite = net.slice(0, Math.ceil(net.length * 0.4)).trim()
  return `⟦${net}${/\s/.test(net) ? ' ' : ''}${suite}⟧`
}
if (parametres.get('langue') === 'longue') langue.essai.transformer = allonger

const LENTEUR = 3000
const WEBHOOK = /^https:\/\/(\w+\.)?discord\.com\/api\/webhooks\//

let lectures = 0
function surprendre(f: FicheDemo) {
  const { surprise } = monde
  if (!surprise || !f.dossier.some((x) => x.conflit)) return
  monde.surprise = null
  setTimeout(() => {
    const liste = surprise === 'ligne' ? f.workshop : f.dossier
    liste.find((x) => x.conflit)!.empreinte = 'neuve'
    if (surprise === 'ligne') Object.assign(f.c, { versionEnLigne: 5, date: secondes() })
    if (surprise !== 'muet') annoncer(f)
  }, 2500 / vitesse)
}

// ─── Demandes au moteur ──────────────────────────────────────────────────────────────────────────

const assistant = creerAssistant(() => moteur)
const miseAJour = creerMiseAJour(() => assistant.demande())

const moteur: Moteur = {
  async demarrage() {
    const langues = { en: 'en', longue: 'fr', fr: 'fr' } as Record<string, string>
    return structuredClone({
      nom: productName,
      steam: monde.steam,
      premierLancement: monde.premier,
      reglages: monde.reglages,
      version: miseAJour.version,
      lecture: monde.lecture,
      limite: LIMITE,
      langueSysteme: langues[parametres.get('langue') ?? 'fr'] ?? 'en',
      reprises: monde.reprises,
    })
  },
  async lireReglages() {
    return structuredClone(monde.reglages)
  },
  async ecrireReglages(reglages) {
    await pause(40)
    const { salons, discordConfigure } = monde.reglages
    Object.assign(monde.reglages, structuredClone(reglages), { salons, discordConfigure })
  },
  async enregistrerSalon({ url, ...voulu }) {
    await pause(200)
    const { salons } = monde.reglages
    if (url === null ? voulu.id === null : !WEBHOOK.test(url)) throw PANNES.discordRefus()
    const id = voulu.id ?? String(Math.max(0, ...salons.map((s) => Number(s.id))) + 1)
    const pris = (c: string) => voulu.contents?.includes(c) ?? false
    const sans = (contents: string[] | null) =>
      contents?.filter((c) => !pris(c)) ?? (voulu.contents ? null : [])
    const neufs = salons.map((s) =>
      s.id === id ? { ...voulu, id } : { ...s, contents: sans(s.contents) },
    )
    monde.reglages.salons = voulu.id === null ? [...neufs, { ...voulu, id }] : neufs
    monde.reglages.discordConfigure = true
  },
  async retirerSalon(id) {
    await pause(80)
    monde.reglages.salons = monde.reglages.salons.filter((s) => s.id !== id)
    monde.reglages.discordConfigure = monde.reglages.salons.length > 0
  },
  async testerSalon() {
    await pause(600)
  },
  async annoncePrevue(id) {
    const { discordActif, salons } = monde.reglages
    if (!discordActif) return null
    const salon = salons.find((s) => s.contents?.includes(id)) ?? salons.find((s) => !s.contents)
    if (salon) return { nom: salon.nom, de: null }
    return monde.discordDe ? { nom: '', de: monde.discordDe } : null
  },

  async demanderImages(ids) {
    await pause(200)
    for (const id of ids) {
      const f = monde.fiches.get(id)
      if (f?.page.image) canaux.image.emettre({ id, image: f.page.image })
    }
  },
  async fiche(id) {
    await pause(120)
    return structuredClone(fiche(id).page)
  },
  async modifierFiche(id, modification) {
    exigerEcriture()
    const f = fiche(id)
    await pause(700)
    const { image: chemin, ...reste } = modification
    Object.assign(f.page, reste)
    if (chemin) f.c.image = f.page.image = image('foret')
    if (reste.titre) f.c.nom = f.c.titreWorkshop = reste.titre
    annoncer(f)
    return structuredClone(f.page)
  },

  async listerContents() {
    await pause(15)
    const debut = lectures++ === 0
    if (monde.premier) return []
    return suivis().map((f) => {
      const c = calculer(f)
      const garde = ['inconnu', 'distant'].includes(c.etat)
      return structuredClone(debut && !garde ? { ...c, etat: 'verification' as const } : c)
    })
  },
  async verifier(ids) {
    await pause(150)
    if (monde.racineAbsente) throw PANNES.racineAbsente(RACINE)
    if (monde.premier) {
      monde.premier = false
      for (const f of suivis()) {
        f.ailleurs = f.c.dossier
        Object.assign(f.c, {
          dossier: null,
          etat: 'distant',
          fichiers: 0,
          baseVersion: null,
          vignettes: [],
        })
      }
    }
    for (const f of ids ? ids.map(fiche) : suivis()) {
      if (f.c.etat !== 'distant') annoncer(f)
      if (suivis().length < 50) await pause(12)
    }
  },
  async changements(id) {
    const f = fiche(id)
    await pause(40)
    surprendre(f)
    return structuredClone({
      id,
      dossier: f.dossier,
      workshop: f.surPlace ? f.workshop : null,
      noteProposee: f.dossier.some((x) => x.coche) ? f.note : '',
    })
  },
  async controler(id) {
    await pause(200)
    return structuredClone(rapportDe(fiche(id)))
  },
  async apercu(id, chemin, cote) {
    await pause(40)
    const double = antiDoublon.apercu(id, chemin, cote)
    if (double) return double
    const f = fiche(id)
    if (cote === 'workshop' && !f.surPlace) throw PANNES.apercu()
    const tous = [...new Map([...f.dossier, ...f.workshop].map((y) => [y.chemin, y])).values()]
    const x = tous.find((y) => y.chemin === chemin)
    if (!x) throw PANNES.apercu()
    return creerApercu(id, x, cote, cote === 'dossier' ? f.dossier : tous)
  },

  async vignettes(id, cote, chemins) {
    await pause(60)
    const { dossier, workshop } = fiche(id)
    const tous = [...dossier, ...workshop]
    return chemins.map((chemin) => {
      const x = tous.find((y) => y.chemin === chemin) ?? changement(chemin, 'ajoute', 700)
      return creerApercu(id, x, cote, tous).url
    })
  },

  async apercuImage(chemin) {
    await pause(60)
    if (chemin.endsWith('.psd')) throw PANNES.imageRefusee()
    return image('foret')
  },

  async cocher(id, chemins, coche) {
    const f = fiche(id)
    const vises = new Set(chemins)
    for (const x of f.dossier) if (vises.has(x.chemin)) x.coche = coche
    for (const chemin of chemins) f.decisions.add(chemin)
    await pause(20)
    annoncer(f)
  },
  ...dossiers,
  ...envois,
  ...antiDoublon.commandes,
  ...assistant.commandes,
  ...miseAJour.commandes,

  async historique(id) {
    await pause(60)
    return structuredClone(fiche(id).versions)
  },

  async ouvrirDossier() {},
  async ouvrirPage() {},
  async ouvrirHistoriqueSteam() {},
  async ouvrirSauvegardes() {},
  async ouvrirJournal() {},
  async ouvrirAideDiscord() {},
  async ouvrirSteam() {
    await pause(1200)
    monde.steam = { connecte: true, nom: MOI, steamId: '76561202255230000', raison: null }
    canaux.steam.emettre(monde.steam)
  },
  async quitter(terminer) {
    document.documentElement.dataset.quitter = String(terminer)
  },

  surSteam: canaux.steam.ecouter,
  surContent: canaux.content.ecouter,
  surImage: canaux.image.ecouter,
  surTache: canaux.tache.ecouter,
  surTaches: canaux.taches.ecouter,
  surAssistant: canaux.assistant.ecouter,
  surMiseAJour: canaux.miseAJour.ecouter,
  surAvancementDossiers: canaux.avancement.ecouter,
  surMontrerEnvois: (suite) => canaux.montrer.ecouter(() => suite()),
}

const essai = {
  appels: [] as { nom: string; arguments: unknown[] }[],
  dossier: null as string | null,
  image: 'C:\\images\\foret.png',
}
Object.assign(window, { essai })

const noter = (source: Moteur): Moteur =>
  new Proxy(source, {
    get(cible, nom: keyof Moteur) {
      const commande = cible[nom] as (...a: unknown[]) => unknown
      return (...arguments_: unknown[]) => {
        if (nom.startsWith('sur')) return commande(...arguments_)
        essai.appels.push({ nom, arguments: arguments_ })
        if (!lent || nom === 'proposerLiens' || nom === 'enregistrerLiens')
          return commande(...arguments_)
        return pause(LENTEUR).then(() => commande(...arguments_))
      }
    },
  })

export function creerMoteurDemo(): Plateforme {
  let agrandie = false
  const taille = new Canal<null>()
  if (monde.lancer.length)
    setTimeout(() => {
      void moteur.publier(
        monde.lancer.map((id) => ({
          id,
          chemins: null,
          exclure: [],
          note: '',
          discord: false,
          retraitsConfirmes: false,
        })),
      )
      if (monde.montrer) setTimeout(() => canaux.montrer.emettre(null), 6000 / vitesse)
    }, 600 / vitesse)
  return {
    moteur: noter(moteur),
    fenetre: {
      async deplacer() {},
      async reduire() {},
      async basculerTaille() {
        agrandie = !agrandie
        taille.emettre(null)
      },
      estAgrandie: async () => agrandie,
      surTaille: (suite) => taille.ecouter(() => suite()),
      surFermeture: async () => () => {},
      choisirDossier: async () => essai.dossier ?? (monde.premier ? RACINE : chateau().dossier),
      choisirImage: async () => essai.image,
      async copier(texte) {
        essai.appels.push({ nom: 'copier', arguments: [texte] })
      },
    },
  }
}
