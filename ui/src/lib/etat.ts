import type { Ligne } from './lignes'
import { enSuspens, estActive } from './taches'
import type { Tache } from './types'

export function etatConnu(c: Ligne): Exclude<Ligne['etat'], 'verification'> {
  if (c.etat === 'a_jour' && c.baseVersion === null) return 'inconnu'
  if (c.etat !== 'verification') return c.etat
  if (c.erreur) return 'erreur'
  if (c.baseVersion === null) return c.conflits ? 'a_trancher' : 'inconnu'
  if (c.conflits) return 'conflit'
  if (c.aRecuperer === null || c.aRecuperer > 0)
    return c.aPublier > 0 ? 'recuperer_puis_publier' : 'a_recuperer'
  return c.aPublier > 0 ? 'a_publier' : 'a_jour'
}

export type Situation =
  | 'encours'
  | 'echec'
  | 'suspens'
  | 'nouveau'
  | 'distant'
  | 'inconnu'
  | 'dossier'
  | 'erreur'
  | 'choisir'
  | 'telecharger'
  | 'publier'
  | 'jour'

export function situationDe(c: Ligne, tache: Tache | undefined): Situation {
  if (tache && estActive(tache)) return 'encours'
  const etat = etatConnu(c)
  const action = tache?.erreur?.action
  if (tache?.phase === 'echec' && action !== 'recuperer' && action !== 'aucune') return 'echec'
  if (tache && enSuspens(tache)) return 'suspens'
  switch (etat) {
    case 'nouveau':
    case 'distant':
    case 'inconnu':
    case 'erreur':
      return etat
    case 'dossier_vide':
    case 'dossier_absent':
      return 'dossier'
    case 'conflit':
    case 'a_trancher':
      return 'choisir'
    case 'a_recuperer':
    case 'recuperer_puis_publier':
      return c.horsOutil ? 'inconnu' : 'telecharger'
    case 'a_publier':
      return 'publier'
    case 'a_jour':
      return 'jour'
  }
}

export const GROUPES = ['publier', 'telecharger', 'choisir', 'regler', 'jour', 'loin'] as const

export type Groupe = (typeof GROUPES)[number]

export const REPLIABLES = ['jour', 'loin'] as const

export type Repliable = (typeof REPLIABLES)[number]

export function groupeDe(c: Ligne): Groupe {
  const situation = situationDe(c, undefined)
  switch (situation) {
    case 'publier':
    case 'telecharger':
    case 'choisir':
    case 'jour':
      return situation
    case 'distant':
      return 'loin'
    default:
      return 'regler'
  }
}

export function lancable(
  c: Ligne,
  situation: Situation,
): 'publier' | 'telecharger' | 'verifier' | null {
  if (situation === 'publier') return c.peutPublier ? 'publier' : null
  if (situation === 'telecharger') return 'telecharger'
  return situation === 'inconnu' ? 'verifier' : null
}
