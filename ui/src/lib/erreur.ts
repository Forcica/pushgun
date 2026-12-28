import type { Erreur } from './types'

export function enErreur(cause: unknown): Erreur {
  if (cause && typeof cause === 'object' && 'code' in cause && 'action' in cause)
    return cause as Erreur
  return {
    code: 'inattendu',
    valeurs: {},
    technique: cause instanceof Error ? cause.message : String(cause),
    chemin: null,
    action: 'reessayer',
  }
}
