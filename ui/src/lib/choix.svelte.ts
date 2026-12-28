import { SvelteMap } from 'svelte/reactivity'
import {
  comparerCotes,
  coteChange,
  enChoix,
  memeContenu,
  type ChoixFait,
  type Difference,
} from './assets'
import type { Changements, Choix, Garder } from './types'

export interface Avis {
  noms: string[]
  ou: 'dossier' | 'ligne' | null
  cles: string[]
}

export class ChoixDuContent {
  differences = $state.raw<Difference[]>([])
  private faits = new SvelteMap<string, ChoixFait>()
  private dernierAvis = $state.raw<Avis | null>(null)
  private version = ''
  private lu = false

  avis = $derived(
    this.dernierAvis?.cles.every((cle) => this.faits.has(cle)) ? null : this.dernierAvis,
  )
  restants = $derived(this.differences.filter((d) => !this.faits.has(d.cle)))
  pris = $derived(this.differences.filter((d) => this.faits.get(d.cle)?.garder === 'leur'))
  gardes = $derived(
    this.differences.filter(
      (d) => this.faits.get(d.cle)?.garder === 'mien' && d.mien && d.mien.genre !== 'supprime',
    ),
  )

  intact = $derived(this.faits.size === 0 && !this.avis)
  fichiers = $derived(this.differences.reduce((n, d) => n + d.chemins.length, 0))
  conseil = $derived.by((): Garder | 'recents' | null => {
    const [premiere] = this.differences
    if (!premiere || this.differences.some((d) => !d.conseil)) return null
    return this.differences.every((d) => d.conseil === premiere.conseil)
      ? premiere.conseil
      : 'recents'
  })
  suivreLeConseil(vues: Difference[]): boolean {
    const connues = new Set(vues)
    const neuves = this.differences.filter((d) => !connues.has(d))
    if (neuves.length) {
      this.dernierAvis = {
        noms: neuves.map((d) => d.nom),
        ou: null,
        cles: neuves.map((d) => d.cle),
      }
      return false
    }
    for (const d of this.differences) if (d.conseil) this.choisir(d, d.conseil)
    return true
  }

  garde(cle: string): Garder | null {
    return this.faits.get(cle)?.garder ?? null
  }
  choisir(d: Difference, garder: Garder) {
    this.faits.set(d.cle, { garder, vu: d, version: this.version })
  }
  choisirReste(garder: Garder) {
    for (const d of this.restants) this.choisir(d, garder)
  }
  resultat(): Choix[] {
    return enChoix(this.differences, (d) => this.faits.get(d.cle)!.garder)
  }

  relire(changements: Changements, version: string, aTrancher: boolean): boolean {
    const avant = new Map(this.differences.map((d) => [d.cle, d]))
    const apres = comparerCotes(changements, aTrancher).map((d) => {
      const connue = avant.get(d.cle)
      return connue && connue.conseil === d.conseil && memeContenu(connue, d) ? connue : d
    })
    const change: { d: Difference; ou: Avis['ou'] }[] = []
    for (const d of apres) {
      const fait = this.faits.get(d.cle)
      if (fait) {
        if (memeContenu(fait.vu, d)) continue
        this.faits.delete(d.cle)
        change.push({ d, ou: coteChange(fait.vu, d, fait.version === version) })
      } else if (this.lu && !avant.has(d.cle) && this.faits.size)
        change.push({ d, ou: this.version === version ? 'dossier' : 'ligne' })
    }
    const cles = new Set(apres.map((d) => d.cle))
    for (const cle of [...this.faits.keys()]) if (!cles.has(cle)) this.faits.delete(cle)

    if (change.length) {
      const cote = change[0]!.ou
      this.dernierAvis = {
        noms: change.map(({ d }) => d.nom),
        ou: change.every(({ ou }) => ou === cote) ? cote : null,
        cles: change.map(({ d }) => d.cle),
      }
    }
    this.version = version
    this.lu = true
    if (apres.length !== this.differences.length || apres.some((d, i) => d !== this.differences[i]))
      this.differences = apres
    return change.length === 0
  }
}
