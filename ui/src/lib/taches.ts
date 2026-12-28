import type { Sens, Tache } from './types'

const TERMINEES: readonly string[] = ['fini', 'bloque', 'echec', 'annule']

export const estActive = (tache: Tache) => !TERMINEES.includes(tache.phase)

export const enSuspens = (tache: Tache) =>
  tache.sens === 'publier' && tache.phase === 'fini' && tache.erreur?.code === 'pas_encore_visible'

export const litEnLigne = (tache: Tache) =>
  tache.sens === 'publier' && tache.phase === 'telechargement'

export function partDe(t: Tache): number {
  const part = t.total ? Math.min(1, t.fait / t.total) : 0
  if (t.sens === 'publier')
    switch (t.phase) {
      case 'telechargement':
        return 0.1 * part
      case 'gma':
        return 0.1 + 0.1 * part
      case 'attente':
      case 'verification':
        return t.prete ? 0.2 : 0
      case 'steam':
        return 0.2 + 0.75 * part
      case 'discord':
        return 0.97
    }
  if (t.sens === 'doublons') return t.phase === 'telechargement' ? part : 0
  if (t.phase === 'telechargement') return 0.8 * part
  if (t.phase === 'application') return 0.8 + 0.2 * part
  return t.phase === 'fini' ? 1 : 0
}

export interface Lot {
  sens: Exclude<Sens, 'doublons'> | null
  rang: number
  total: number
  part: number
  annulables: Tache[]
}

export function lotDe(taches: Tache[], part: (t: Tache) => number): Lot | null {
  const lot = taches.filter((t) => t.sens !== 'doublons' && t.phase !== 'annule')
  const actives = lot.filter(estActive)
  if (!actives.length) return null
  const total = lot.length
  const sens = new Set(actives.map((t) => t.sens as Exclude<Sens, 'doublons'>))
  return {
    sens: sens.size === 1 ? [...sens][0]! : null,
    rang: total - actives.length + 1,
    total,
    part: lot.reduce((somme, t) => somme + (estActive(t) ? part(t) : 1), 0) / total,
    annulables: actives.filter((t) => t.annulable),
  }
}
