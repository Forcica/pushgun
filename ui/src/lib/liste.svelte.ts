import { app } from './application.svelte'
import {
  aChoisir,
  aplatir,
  estCoche,
  etatCase,
  parType,
  regrouper,
  seul,
  type Element,
  type LigneDAssets,
} from './assets'
import { etatConnu } from './etat'
import type { Ligne } from './lignes'
import { parChemin, trierElements } from './tri'
import type { Changement } from './types'

const COURTE = 12

export class ListeDuContent {
  constructor(private lire: () => Ligne | null) {}

  private c = $derived.by(() => this.lire())
  situation = $derived(this.c ? app.contents.situation(this.c.id) : 'jour')
  sens = $derived.by((): 'publier' | 'telecharger' | 'choisir' | null => {
    if (!this.c) return null
    switch (etatConnu(this.c)) {
      case 'a_publier':
      case 'a_jour':
        return 'publier'
      case 'a_recuperer':
      case 'recuperer_puis_publier':
        return this.c.horsOutil ? null : 'telecharger'
      case 'conflit':
      case 'a_trancher':
        return 'choisir'
      default:
        return null
    }
  })
  private lus = $derived.by(() => {
    void app.lectures.tour
    return this.c ? app.lectures.listes.get(this.c.id) : undefined
  })
  lue = $derived(
    this.sens === null || (!!this.lus && (this.sens === 'publier' || this.lus.workshop !== null)),
  )
  enLecture = $derived(this.sens !== null && !this.lus)
  cases = $derived(this.sens === 'publier' && this.situation !== 'encours')

  private sources = $derived.by((): Changement[] => {
    if (!this.lus) return []
    return this.sens === 'publier'
      ? this.lus.dossier.slice()
      : this.sens === 'telecharger' || this.sens === 'choisir'
        ? (this.lus.workshop ?? [])
        : []
  })
  private tous = $derived.by((): Element[] => {
    if (this.sens !== 'choisir') return regrouper(this.sources).map(seul)
    if (!this.c) return []
    const { differences } = app.lectures.choix.de(this.c.id)
    const cles = new Set(differences.map((d) => d.cle))
    const reste = etatConnu(this.c) === 'a_trancher' ? [] : regrouper(this.sources)
    return [
      ...differences.map(aChoisir),
      ...reste.filter((asset) => !cles.has(asset.cle)).map(seul),
    ]
  })
  changements = $derived(this.tous.flatMap((e) => e.changements))
  private enOrdreDeChemin = $derived(parChemin(this.tous))
  elements = $derived(trierElements(this.enOrdreDeChemin, app.contents.triDeFichiers))
  lignes = $derived.by((): LigneDAssets[] =>
    app.contents.triDeFichiers === 'type' && this.elements.length > COURTE
      ? aplatir(parType(this.elements))
      : this.elements.map((element) => ({
          sorte: 'asset',
          cle: element.cle,
          element,
        })),
  )
  tout = $derived.by(() => {
    void app.lectures.tour
    return etatCase(this.sources, estCoche)
  })

  autres = $derived(this.enOrdreDeChemin.filter((e) => !e.difference).flatMap((e) => e.changements))
  coches = $derived.by(() => {
    void app.lectures.tour
    return this.sources.filter((x) => x.coche).length
  })
  private peser(garder: (x: Changement) => boolean): number {
    const pesants = this.sources.filter((x) => x.genre !== 'supprime' && garder(x))
    return pesants.reduce((total, x) => total + x.taille, 0)
  }
  taille = $derived(this.peser(() => true))
  poids = $derived.by(() => {
    void app.lectures.tour
    return this.peser((x) => x.coche || this.sens !== 'publier')
  })
  suppressions = $derived.by(() => {
    if (this.sens !== 'publier' || !this.c || this.c.aPublier <= this.coches) return []
    return this.sources.filter((x) => x.genre === 'supprime' && !x.coche)
  })

  repos = $derived(
    this.situation === 'jour' ||
      (this.situation === 'publier' &&
        this.coches === 0 &&
        app.taches.fini(this.c?.id ?? '')?.sens === 'publier'),
  )
  ouvert = $derived.by((): Element | null => {
    if (!this.c || !this.elements.length) return null
    const { asset } = app.contents.vue(this.c.id)
    const choisi = this.elements.find((e) => e.cle === asset)
    return choisi ?? (this.repos ? null : this.elements[0]!)
  })
}
