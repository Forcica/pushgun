import { SvelteMap, SvelteSet } from 'svelte/reactivity'
import type { Application } from '../application.svelte'
import {
  groupeDe,
  GROUPES,
  lancable,
  situationDe,
  type Groupe,
  type Repliable,
  type Situation,
} from '../etat'
import { aNommer, ligneDuContent, ligneDuDossier, type Ligne } from '../lignes'
import { garder, lire } from '../memoire'
import { comparerNoms, nommer } from '../noms'
import { enSuspens } from '../taches'
import { trierContents, trisPour, type Tri, type TriDeFichiers } from '../tri'
import type { Content, Id } from '../types'
import { ParContent } from './par-content.svelte'

export type Onglet = 'changements' | 'historique' | 'fiche' | 'doublons'
type Remarque = 'interdits' | 'horsListe'

class Vue {
  onglet = $state<Onglet>('changements')
  asset = $state<string | null>(null)
  version = $state(0)
  remarque = $state<Remarque | null>(null)
}

export class Contents {
  tous = $state.raw<Content[]>([])
  annonces = new SvelteMap<Id, number>()
  resteLEtapeDeux = new SvelteSet<Id>()
  private imagesDemandees = new Set<Id>()

  constructor(private app: Application) {}

  // ─── Lignes ────────────────────────────────────────────────────────────────────────────────────

  lignes = $derived.by((): Ligne[] => {
    const lignes = [
      ...this.tous.map(ligneDuContent),
      ...this.app.dossiers.nouveaux.map(ligneDuDossier),
    ]
    const noms = nommer(lignes.map(aNommer))
    return lignes
      .map((c) => ({ ...c, ...noms.get(c.id)! }))
      .sort((a, b) => comparerNoms(a.complet, b.complet))
  })
  parId = $derived(new Map(this.lignes.map((c) => [c.id, c])))
  private situations = $derived(
    new Map(this.lignes.map((c) => [c.id, situationDe(c, this.app.taches.de(c.id))])),
  )
  situation(id: Id): Situation {
    return this.situations.get(id) ?? 'jour'
  }
  lancables = $derived(
    this.lignes.flatMap((c) => {
      const action = lancable(c, this.situation(c.id))
      return action ? [{ c, action }] : []
    }),
  )

  // ─── Ordre et groupes ──────────────────────────────────────────────────────────────────────────

  recherche = $state('')
  private triVoulu = $state<Tri>(lire('tri', 'recents'))
  triDeFichiers = $state<TriDeFichiers>(lire('tri_fichiers', 'type'))
  tris = $derived(trisPour(this.lignes))
  tri = $derived(this.tris.includes(this.triVoulu) ? this.triVoulu : 'nom')
  trier(tri: Tri) {
    garder('tri', (this.triVoulu = tri))
  }
  trierFichiers(tri: TriDeFichiers) {
    garder('tri_fichiers', (this.triDeFichiers = tri))
  }

  groupes = $derived.by(() => {
    const groupes = Object.fromEntries(
      GROUPES.map((groupe): [Groupe, Ligne[]] => [groupe, []]),
    ) as Record<Groupe, Ligne[]>
    for (const c of trierContents(this.lignes, this.tri)) groupes[groupeDe(c)].push(c)
    return groupes
  })
  aTraiter = $derived.by(() => {
    const { publier, telecharger, choisir, regler } = this.groupes
    return [...publier, ...telecharger, ...choisir, ...regler]
  })
  private ouverts = $state.raw<Record<Repliable, boolean>>({ jour: false, loin: false })
  estOuvert = (groupe: Repliable) => this.ouverts[groupe]
  basculer(groupe: Repliable) {
    this.ouverts = { ...this.ouverts, [groupe]: !this.ouverts[groupe] }
  }

  // ─── Content ouvert ────────────────────────────────────────────────────────────────────────────

  private choisi = $state<string | null>(null)
  courant = $derived.by<Ligne | null>(() => {
    const choisi = this.choisi === null ? undefined : this.parId.get(this.choisi)
    return choisi ?? (this.app.premier ? null : this.premierALire())
  })
  private premierALire(): Ligne | null {
    return this.aTraiter[0] ?? this.groupes.jour[0] ?? this.groupes.loin[0] ?? null
  }
  choisir(cle: string) {
    this.choisi = cle
  }
  private vues = new ParContent(() => new Vue())
  vue(cle: string): Vue {
    return this.vues.de(cle)
  }

  // ─── Nouvelles du moteur ───────────────────────────────────────────────────────────────────────

  recevoir(recus: Map<Id, Content>) {
    const { taches, verification, assistant, lectures, dossiers } = this.app
    const table = new Map(this.tous.map((c) => [c.id, c]))
    for (const [id, c] of recus) {
      const avant = table.get(id)
      const garderSonDernierEtat = c.etat === 'verification' && avant
      if (garderSonDernierEtat) continue
      verification.noter(id)
      this.annonces.set(id, (this.annonces.get(id) ?? 0) + 1)
      table.set(id, { ...c, image: c.image ?? avant?.image ?? null })
      const changeEnLigne = avant?.versionEnLigne !== c.versionEnLigne
      if (avant && (c.etat === 'a_jour' || changeEnLigne))
        taches.ecarter(id, (t) => t.phase !== 'fini' || enSuspens(t))
      if (assistant.etat.connectes.length && avant?.decoches !== c.decoches)
        lectures.relireLesCases(id)
      if (!['a_jour', 'a_publier'].includes(c.etat)) taches.oublierLeSucces(id)
      if (c.etat === 'a_jour' || changeEnLigne) this.resteLEtapeDeux.delete(id)
    }
    this.tous = [...table.values()]
    dossiers.oublierCeuxQuiSontLies()
  }
  async relire() {
    const { moteur, dossiers } = this.app
    const [contents] = await Promise.all([moteur.listerContents(), this.app.relireReglages()])
    const images = new Map(this.tous.map((c) => [c.id, c.image]))
    this.tous = contents.map((c) => ({ ...c, image: c.image ?? images.get(c.id) ?? null }))
    dossiers.oublierCeuxQuiSontLies()
  }
  demanderImages(ids: Id[]) {
    const manquantes = ids.filter((id) => !this.imagesDemandees.has(id))
    if (!manquantes.length) return
    for (const id of manquantes) this.imagesDemandees.add(id)
    void this.app.moteur.demanderImages(manquantes).catch(() => {})
  }
  recevoirImage(id: Id, image: string) {
    this.tous = this.tous.map((c) => (c.id === id ? { ...c, image } : c))
  }
}
