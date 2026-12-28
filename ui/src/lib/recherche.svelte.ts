import { SvelteMap } from 'svelte/reactivity'
import {
  adresseDe,
  aplatirDoublons,
  parGenre,
  regrouperDoublons,
  type AssetEnDouble,
} from './doublons'
import { enErreur } from './erreur'
import type { Moteur } from './moteur'
import type { Doublon, Doublons, Erreur, Id } from './types'

export class RechercheDeDoublons {
  resultat = $state.raw<Doublons | null>(null)
  bilan = $state(false)
  ouvertVoulu = $state<string | null>(null)
  changer = $state(false)
  private saisie = $state<string | null>(null)
  occupe = $state<'collection' | 'retrait' | null>(null)
  erreur = $state.raw<Erreur | null>(null)
  fait = $state.raw<{ n: number; enLigne: boolean } | null>(null)
  aRepublier = $state(false)
  private tour = 0
  private cases = new SvelteMap<string, boolean>()

  constructor(
    private id: Id,
    private moteur: () => Moteur,
  ) {}

  private assets = $derived(regrouperDoublons(this.resultat?.liste ?? []))
  groupes = $derived(parGenre(this.assets))
  lignes = $derived(aplatirDoublons(this.groupes))

  coche(a: AssetEnDouble): boolean {
    return this.cases.get(a.cle) ?? a.genre === 'identique'
  }
  cocher(assets: AssetEnDouble[], coche: boolean) {
    for (const a of assets) this.cases.set(a.cle, coche)
  }
  coches = $derived(this.assets.filter((a) => this.coche(a)))
  fichiers = $derived(this.coches.reduce((n, a) => n + a.fichiers.length, 0))
  poids = $derived(this.coches.reduce((n, a) => n + a.taille, 0))

  signales = $derived(
    new Map<string, Doublon>(
      this.assets
        .filter((a) => a.genre !== 'copie' && a.ailleurs.length)
        .flatMap((a) =>
          a.fichiers.map((f) => [
            f.chemin,
            { ...f, ailleurs: a.fichiers.flatMap((x) => x.ailleurs) },
          ]),
        ),
    ),
  )

  ouvert = $derived.by((): AssetEnDouble | null => {
    if (this.bilan) return null
    const voulu = this.assets.find((a) => a.cle === this.ouvertVoulu)
    return voulu ?? (this.fait ? null : (this.groupes[0]?.assets[0] ?? null))
  })

  // ─── Collection ────────────────────────────────────────────────────────────────────────────────

  demande = $derived(this.changer || this.resultat?.collection === null)
  private connue = $derived(this.resultat?.collection ?? this.resultat?.proposee ?? null)
  proposee = $derived(this.saisie === null ? (this.resultat?.proposee ?? null) : null)
  lien = $derived(this.saisie ?? (this.connue ? adresseDe(this.connue.item) : ''))
  ecrire(lien: string) {
    this.saisie = lien
    this.erreur = null
  }
  abandonner() {
    this.changer = false
    this.saisie = null
    this.erreur = null
  }

  // ─── Demandes au moteur ────────────────────────────────────────────────────────────────────────

  private async demander(
    occupe: 'collection' | 'retrait',
    faire: (moteur: Moteur) => Promise<Doublons>,
  ): Promise<boolean> {
    if (this.occupe) return false
    this.occupe = occupe
    this.erreur = null
    this.tour++
    try {
      this.resultat = await faire(this.moteur())
      return true
    } catch (cause) {
      this.erreur = enErreur(cause)
      return false
    } finally {
      this.occupe = null
    }
  }

  async lire() {
    const tour = ++this.tour
    try {
      const resultat = await this.moteur().doublons(this.id)
      if (tour === this.tour) this.resultat = resultat
    } catch (cause) {
      if (!this.resultat) this.erreur = enErreur(cause)
    }
  }

  async donner() {
    const lien = this.saisie === null ? this.connue?.item : this.saisie.trim()
    if (!lien) return
    if (!(await this.demander('collection', (m) => m.reglerCollection(this.id, lien)))) return
    this.cases.clear()
    this.saisie = this.ouvertVoulu = this.fait = null
    this.changer = this.bilan = false
  }

  async retirer() {
    const partis = this.coches.flatMap((a) => a.fichiers)
    if (!partis.length) return
    const chemins = partis.map((f) => f.chemin)
    if (await this.demander('retrait', (m) => m.retirerDoublons(this.id, chemins))) {
      this.fait = { n: partis.length, enLigne: partis.some((f) => f.enLigne) }
      this.ouvertVoulu = null
      this.bilan = false
    } else await this.lire()
  }

  async remettre(): Promise<boolean> {
    const ok = await this.demander('retrait', (m) => m.remettreDoublons(this.id))
    if (ok) this.fait = null
    return ok
  }
}
