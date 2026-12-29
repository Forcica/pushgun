import { AntiDoublon } from './application/anti-doublon.svelte'
import { Contents } from './application/contents.svelte'
import { Dossiers } from './application/dossiers.svelte'
import { Envois } from './application/envois.svelte'
import { Lectures } from './application/lectures.svelte'
import { Taches } from './application/taches.svelte'
import { Verification } from './application/verification.svelte'
import { LienAssistant } from './assistant.svelte'
import { enErreur } from './erreur'
import { langue } from './langue.svelte'
import { garder, lire, limiter } from './memoire'
import { LienMiseAJour, type Nouveautes } from './mise-a-jour.svelte'
import type { Fenetre, Moteur, Plateforme } from './moteur'
import { estDe, phrasesDErreur, t, type Lecteur } from './textes'
import type {
  Content,
  DemandeAssistant,
  Demarrage,
  Erreur,
  Id,
  Reglages,
  Steam,
  Tache,
} from './types'

type Boite =
  | { nom: 'ajouter'; dossier: string | null }
  | { nom: 'prendre' }
  | { nom: 'tout' }
  | { nom: 'reglages' }
  | { nom: 'assistant' }
  | { nom: 'webhook'; id: string | null }
  | { nom: 'fermer' }
  | ({ nom: 'nouveautes' } & Nouveautes)
  | { nom: 'quel'; dossier: string; ancien: Id | null }

const REGLAGES_VIDES: Reglages = {
  dossiers: [],
  discordActif: false,
  discordConfigure: false,
  salons: [],
  exclureInutiles: false,
  joursSauvegarde: 30,
  chercheMaj: true,
  langue: null,
}

const FRAICHEUR = 30_000
const OUVERTURE_DE_STEAM = 60_000
const RETOUR_DE_STEAM = 3000

export class Application {
  moteur!: Moteur
  fenetre!: Fenetre

  nom = $state('')
  version = $state('')
  limite = $state(4_000_000_000)
  lecture = $state(false)
  premier = $state(false)
  maintenant = $state(Date.now())

  taches = new Taches(this)
  contents = new Contents(this)
  lectures = new Lectures(this)
  envois = new Envois(this)
  dossiers = new Dossiers(this)
  doublons = new AntiDoublon(this)
  verification = new Verification(this)
  assistant = new LienAssistant(() => this.moteur)
  miseAJour = new LienMiseAJour(() => this.moteur)

  // ─── Démarrage ─────────────────────────────────────────────────────────────────────────────────

  private montrerLaFenetre!: () => void
  affichable = new Promise<void>((suite) => (this.montrerLaFenetre = suite))

  async demarrer({ moteur, fenetre }: Plateforme) {
    this.moteur = moteur
    this.fenetre = fenetre
    await this.ecouter()
    const [depart, contents, taches] = await Promise.all([
      moteur.demarrage(),
      moteur.listerContents(),
      moteur.listerTaches(),
      this.assistant.lire().catch(() => {}),
      this.miseAJour.lire().catch(() => {}),
    ])
    this.poserSteam(depart.steam)
    this.reglages = depart.reglages
    this.nom = depart.nom
    this.version = depart.version
    this.lecture = depart.lecture
    this.limite = depart.limite
    this.langueSysteme = depart.langueSysteme
    await langue.choisir(depart.reglages.langue ?? depart.langueSysteme)
    this.contents.tous = contents
    this.taches.commencer(taches)
    this.premier = depart.premierLancement && !lire('sans_dossier', false)
    this.annoncerReprises(depart.reprises)
    this.montrerLaFenetre()
    await this.resterAJour()
  }
  private async resterAJour() {
    let verifieLe = 0
    const verifier = (dUnClic: boolean) => {
      verifieLe = performance.now()
      return this.verification.lancer({ dUnClic })
    }
    setInterval(() => (this.maintenant = Date.now()), FRAICHEUR)
    window.addEventListener('focus', () => {
      if (!this.premier && performance.now() - verifieLe >= FRAICHEUR) void verifier(false)
    })
    if (!this.premier) await verifier(true)
  }
  private annoncerReprises([premiere]: Demarrage['reprises']) {
    const c = premiere && this.contents.parId.get(premiere.id)
    if (!c) return
    const cle = premiere.terminee ? 'bande.reprise_finie' : 'bande.reprise_annulee'
    this.dire(() => t(cle, { nom: c.nom }))
  }

  // ─── Nouvelles du moteur ───────────────────────────────────────────────────────────────────────

  private recus = { contents: new Map<Id, Content>(), taches: new Map<number, Tache>() }
  private appliquerBientot = limiter(() => this.appliquer(), 100)

  private ecouter() {
    const { moteur, fenetre } = this
    const noter = (taches: Tache[]) => {
      for (const t of taches) this.recus.taches.set(t.cle, t)
      this.appliquerBientot()
    }
    return Promise.all([
      moteur.surSteam((s) => this.changerSteam(s)),
      moteur.surContent((c) => {
        this.recus.contents.set(c.id, c)
        this.appliquerBientot()
      }),
      moteur.surImage(({ id, image }) => this.contents.recevoirImage(id, image)),
      moteur.surTache((t) => noter([t])),
      moteur.surTaches(noter),
      moteur.surAvancementDossiers(this.dossiers.avancer),
      moteur.surAssistant(this.assistant.recevoir),
      moteur.surMiseAJour(this.miseAJour.recevoir),
      moteur.surMontrerEnvois(() => this.montrerProbleme()),
      fenetre.surFermeture(() => this.demanderFermeture()),
    ])
  }
  appliquer() {
    const { contents, taches } = this.recus
    this.recus = { contents: new Map(), taches: new Map() }
    this.maintenant = Date.now()
    if (contents.size) this.contents.recevoir(contents)
    if (taches.size) this.taches.recevoir(taches)
  }

  // ─── Steam ─────────────────────────────────────────────────────────────────────────────────────

  steam = $state.raw<Steam>({ connecte: true, nom: null, steamId: null, raison: null })
  ouvertureDeSteam = $state(false)
  private finDOuverture: ReturnType<typeof setTimeout> | undefined
  moi = $state<string | null>(lire('moi', null))
  lecteur = $derived<Lecteur>({ moi: this.moi, maintenant: this.maintenant })

  private poserSteam(steam: Steam) {
    this.steam = steam
    if (steam.connecte || steam.raison !== 'ferme') this.ouvertureDeSteam = false
    if (steam.nom && steam.nom !== this.moi) garder('moi', (this.moi = steam.nom))
  }
  private changerSteam(steam: Steam) {
    const revient = !this.steam.connecte && steam.connecte
    this.poserSteam(steam)
    if (revient && !this.premier) void this.verification.lancer({ dUnClic: false })
  }
  async ouvrirSteam() {
    if (this.ouvertureDeSteam) return
    this.ouvertureDeSteam = true
    clearTimeout(this.finDOuverture)
    const delai = this.steam.raison === 'ferme' ? OUVERTURE_DE_STEAM : RETOUR_DE_STEAM
    this.finDOuverture = setTimeout(() => (this.ouvertureDeSteam = false), delai)
    try {
      await this.moteur.ouvrirSteam()
    } catch (cause) {
      this.ouvertureDeSteam = false
      this.signaler(cause)
    }
  }

  // ─── Réglages ──────────────────────────────────────────────────────────────────────────────────

  reglages = $state.raw<Reglages>(REGLAGES_VIDES)
  langueSysteme = 'en'
  private derniereEcriture: Promise<unknown> = Promise.resolve()

  async ecrireReglages(partiel: Partial<Reglages>) {
    this.reglages = { ...this.reglages, ...partiel }
    const ecriture = this.moteur.ecrireReglages(this.reglages)
    this.derniereEcriture = ecriture.catch(() => {})
    await ecriture
  }
  async relireReglages() {
    let ecriture: Promise<unknown>
    let reglages: Reglages
    do {
      ecriture = this.derniereEcriture
      await ecriture
      reglages = await this.moteur.lireReglages()
    } while (ecriture !== this.derniereEcriture)
    this.reglages = reglages
  }
  async choisirLangue(code: string | null) {
    await langue.choisir(code ?? this.langueSysteme)
    await this.ecrireReglages({ langue: code })
    await this.lectures.relireLesNotesProposees()
  }

  // ─── Boîtes et messages ────────────────────────────────────────────────────────────────────────

  boite = $state.raw<Boite | null>(null)
  accord = $derived(this.boite ? null : this.assistant.montree)
  message = $state.raw<{ dire: () => string; erreur: Erreur | null } | null>(null)

  dire(phrase: () => string, erreur: Erreur | null = null) {
    this.message = { dire: phrase, erreur }
  }
  signaler(cause: unknown) {
    const erreur = enErreur(cause)
    const laBandeDeSteamLeDit = !this.steam.connecte && erreur.code.startsWith('steam_')
    if (laBandeDeSteamLeDit) return
    this.dire(() => {
      const { titre, detail } = phrasesDErreur(erreur)
      return t('bande.erreur', { titre, detail })
    }, erreur)
  }
  faire(action: Promise<unknown>): Promise<void> {
    return action.then(
      () => {},
      (cause) => this.signaler(cause),
    )
  }
  agir(erreur: Erreur, id: Id) {
    const dossier = this.contents.parId.get(id)?.dossier
    switch (erreur.action) {
      case 'ouvrir_steam':
        return this.ouvrirSteam()
      case 'choisir_dossier':
        if (estDe('lien_douteux', erreur) && dossier)
          return void (this.boite = { nom: 'quel', dossier, ancien: id })
        return this.dossiers.montrer(id)
      case 'ouvrir_page':
        return this.faire(this.moteur.ouvrirPage(id))
      case 'ouvrir_dossier':
        return this.faire(this.moteur.ouvrirDossier(id))
    }
  }
  private montrerProbleme() {
    const { contents } = this
    this.boite = null
    const probleme =
      contents.lignes.find((c) => contents.situation(c.id) === 'echec') ??
      contents.lignes.find((c) => contents.situation(c.id) === 'choisir')
    if (probleme) contents.choisir(probleme.id)
  }
  demanderFermeture() {
    if (this.taches.envois.length) this.boite = { nom: 'fermer' }
    else void this.moteur.quitter(false)
  }
  async choisirImage(): Promise<{ chemin: string; url: string | null } | null> {
    const chemin = await this.fenetre.choisirImage(t('ajouter.boite_image'), t('ajouter.image'))
    if (!chemin) return null
    try {
      return { chemin, url: await this.moteur.apercuImage(chemin) }
    } catch (cause) {
      const erreur = enErreur(cause)
      if (estDe('image_refusee', erreur)) throw erreur
      return { chemin, url: null }
    }
  }

  // ─── Assistant ─────────────────────────────────────────────────────────────────────────────────

  async repondreAssistant(demande: DemandeAssistant, accord: boolean, image: string | null) {
    const { cle, id, action } = demande
    if (accord && id) this.noterCeQueFera(action, id)
    const compte = await this.assistant.repondre(cle, accord, image)
    if (!compte && accord && this.assistant.etat.demande?.cle !== cle)
      this.dire(() => t('assistant.trop_tard'))
    if (compte && accord && id && action.genre === 'modifier_fiche')
      await this.lectures.lireFiche(id)
  }
  private noterCeQueFera(action: DemandeAssistant['action'], id: Id) {
    if (action.genre === 'publier')
      this.taches.noterCeQuiPart(id, action.fichiers.length, action.supprimes)
    if (action.genre === 'telecharger' && action.modifies + action.supprimes > 0)
      this.taches.noterSiRemplace(id, true)
    if (action.genre === 'resoudre' && action.pris.length) this.taches.noterSiRemplace(id, true)
  }
  async couperAssistant() {
    await this.assistant.couper()
    this.dire(() =>
      t(this.taches.envoiDeLAssistant ? 'assistant.coupe_pendant_envoi' : 'assistant.coupe'),
    )
  }
}

export const app = new Application()
