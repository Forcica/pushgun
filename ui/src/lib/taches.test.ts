import { describe, expect, it } from 'vitest'
import { lotDe, partDe } from './taches'
import type { Tache } from './types'

const tache = (partiel: Partial<Tache> = {}): Tache => ({
  cle: 1,
  id: '1',
  sens: 'publier',
  prete: false,
  phase: 'attente',
  fait: 0,
  total: 0,
  annulable: true,
  version: null,
  envoyes: null,
  dureeMs: null,
  essai: 1,
  erreur: null,
  ...partiel,
})

it('l’avancement ne recule jamais', () => {
  const phases = [
    tache({ phase: 'attente' }),
    tache({ phase: 'telechargement', fait: 1, total: 2 }),
    tache({ phase: 'gma', fait: 1, total: 2 }),
    tache({ phase: 'attente', prete: true }),
    tache({ phase: 'steam', fait: 1, total: 2 }),
    tache({ phase: 'steam', fait: 9, total: 2 }),
    tache({ phase: 'discord' }),
    tache({ phase: 'fini' }),
  ].map(partDe)
  expect(phases).toEqual(phases.toSorted((a, b) => a - b))
  expect(phases.at(-1)).toBe(1)
})

it('une recherche de doublons avance avec son téléchargement', () => {
  const phases = [
    tache({ sens: 'doublons', phase: 'verification' }),
    tache({ sens: 'doublons', phase: 'controle' }),
    tache({ sens: 'doublons', phase: 'telechargement', fait: 1, total: 4 }),
    tache({ sens: 'doublons', phase: 'telechargement', fait: 4, total: 4 }),
  ].map(partDe)
  expect(phases).toEqual([0, 0, 0.25, 1])
})

describe('« Vérification 3 sur 23 »', () => {
  const comparaison = (cle: number, partiel: Partial<Tache> = {}) =>
    tache({ cle, id: String(cle), sens: 'comparer', ...partiel })
  const moitie = () => 0.5

  it('compte ce qui a fini, même mal, et ce qui avance', () => {
    const lot = [
      comparaison(1, { phase: 'fini' }),
      comparaison(2, { phase: 'echec' }),
      comparaison(3, { phase: 'application', annulable: false }),
      comparaison(4),
    ]
    expect(lotDe(lot, (t) => (t.cle === 3 ? 0.4 : 0))).toMatchObject({
      sens: 'comparer',
      rang: 3,
      total: 4,
      part: 0.6,
    })
    expect(lotDe(lot, moitie)!.annulables.map((t) => t.cle)).toEqual([4])
  })
  it('oublie ce qu’on a arrêté, et les recherches de doublons', () => {
    const lot = [
      comparaison(1, { phase: 'application' }),
      comparaison(2, { phase: 'annule' }),
      comparaison(3, { sens: 'doublons' }),
    ]
    expect(lotDe(lot, moitie)).toMatchObject({ rang: 1, total: 1 })
  })
  it('ne nomme pas un mélange, et se tait quand tout est fini', () => {
    expect(lotDe([comparaison(1), comparaison(2, { sens: 'publier' })], moitie)!.sens).toBeNull()
    expect(lotDe([comparaison(1, { phase: 'fini' })], moitie)).toBeNull()
  })
})
