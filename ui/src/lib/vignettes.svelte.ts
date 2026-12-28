import { SvelteMap } from 'svelte/reactivity'
import { app } from './application.svelte'
import type { Cote, Id } from './types'

export interface Miniature {
  id: Id
  cote: Cote
  chemin: string
  empreinte: string
}

const REPOS = 60
const PATIENCE = 400
const PLAFOND = 1500

const cleDe = ({ id, cote, chemin, empreinte }: Miniature) =>
  [id, cote, chemin, empreinte].join('\n')

const lues = new SvelteMap<string, string | null>()
const voulues = new Map<string, { quoi: Miniature; fois: number }>()
let prevu: ReturnType<typeof setTimeout> | undefined
let attendDepuis: number | null = null

async function lireEnsemble(ensemble: [string, Miniature][]) {
  const { id, cote } = ensemble[0]![1]
  const images = await app.moteur
    .vignettes(
      id,
      cote,
      ensemble.map(([, m]) => m.chemin),
    )
    .catch(() => [])
  for (const [i, [cle]] of ensemble.entries()) lues.set(cle, images[i] ?? null)
  for (const cle of lues.keys()) {
    if (lues.size <= PLAFOND) break
    lues.delete(cle)
  }
}
function prevoir() {
  attendDepuis ??= performance.now()
  clearTimeout(prevu)
  prevu = setTimeout(envoyer, Math.min(REPOS, attendDepuis + PATIENCE - performance.now()))
}
function envoyer() {
  attendDepuis = null
  const ensembles = new Map<string, [string, Miniature][]>()
  for (const [cle, { quoi }] of voulues) {
    const lieu = `${quoi.id} ${quoi.cote}`
    ensembles.set(lieu, [...(ensembles.get(lieu) ?? []), [cle, quoi]])
  }
  voulues.clear()
  for (const ensemble of ensembles.values()) void lireEnsemble(ensemble)
}

export class Miniatures {
  private demandees = $derived.by(() => this.lire())
  private cles = $derived(this.demandees.map(cleDe))
  private pretes = $derived(this.cles.every((cle) => lues.has(cle)))
  private anciennes = $state.raw<(string | null)[]>([])
  urls = $derived(
    this.pretes
      ? this.cles.map((cle) => lues.get(cle)!)
      : this.anciennes.slice(0, this.cles.length),
  )

  constructor(private lire: () => Miniature[]) {
    $effect(() => {
      if (this.pretes) this.anciennes = this.urls
    })
    $effect(() => {
      const manquantes = this.demandees.filter((m) => !lues.has(cleDe(m)))
      if (!manquantes.length) return
      for (const quoi of manquantes) {
        const cle = cleDe(quoi)
        voulues.set(cle, { quoi, fois: (voulues.get(cle)?.fois ?? 0) + 1 })
      }
      prevoir()
      return () => {
        for (const m of manquantes) {
          const cle = cleDe(m)
          const voulue = voulues.get(cle)
          if (voulue && --voulue.fois <= 0) voulues.delete(cle)
        }
      }
    })
  }
}
