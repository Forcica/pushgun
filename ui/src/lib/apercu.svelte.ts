import { untrack } from 'svelte'
import { app } from './application.svelte'
import type { Asset } from './assets'
import type { Apercu, Cote, Id } from './types'

export interface Source {
  id: Id
  chemin: string
  cote: Cote
  empreinte: string
}

export function sourceDe(id: Id, asset: Asset, cote: Cote): Source {
  const { changements } = asset
  const { chemin } = changements.find((x) => x.chemin === asset.chemin) ?? changements[0]!
  return { id, chemin, cote, empreinte: changements.map((x) => x.empreinte).join() }
}

export class ApercuDUnCote {
  vue = $state.raw<Apercu | 'lecture' | 'erreur' | null>(null)

  constructor(lire: () => Source | null) {
    const signature = $derived(JSON.stringify(lire()))
    $effect(() => {
      void signature
      const source = untrack(lire)
      this.vue = source ? 'lecture' : null
      if (!source) return
      let actuel = true
      app.moteur.apercu(source.id, source.chemin, source.cote).then(
        (vue) => actuel && (this.vue = vue),
        () => actuel && (this.vue = 'erreur'),
      )
      return () => (actuel = false)
    })
  }

  get lu(): Apercu | null {
    return typeof this.vue === 'object' ? this.vue : null
  }
}
