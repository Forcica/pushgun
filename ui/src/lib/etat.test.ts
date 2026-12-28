import { describe, expect, it } from 'vitest'
import { etatConnu, groupeDe, lancable, situationDe, type Situation } from './etat'
import type { Ligne } from './lignes'
import type { ActionErreur, Tache } from './types'

const ligne = (partiel: Partial<Ligne> = {}): Ligne => ({
  id: '1',
  nom: 'Armes',
  debut: null,
  complet: 'Armes',
  cherche: 'armes',
  titreWorkshop: 'Armes',
  dossier: 'D:\\contents\\Armes',
  dossierNom: 'Armes',
  image: null,
  etat: 'a_jour',
  aPublier: 0,
  decoches: 0,
  aRecuperer: 0,
  conflits: 0,
  conseil: null,
  raisonConseil: null,
  aTelecharger: 0,
  baseVersion: 3,
  versionEnLigne: 3,
  auteur: null,
  date: null,
  modifieIci: null,
  vignettes: [],
  horsOutil: false,
  taille: 1,
  fichiers: 1,
  peutPublier: true,
  erreur: null,
  lien: null,
  ...partiel,
})
const tache = (partiel: Partial<Tache> = {}): Tache => ({
  cle: 1,
  id: '1',
  sens: 'publier',
  prete: false,
  phase: 'steam',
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
const echec = (action: ActionErreur, code = 'x') =>
  tache({ phase: 'echec', erreur: { code, valeurs: {}, technique: null, chemin: null, action } })

describe('situation', () => {
  it.each<[Partial<Ligne>, Situation]>([
    [{ etat: 'a_publier', aPublier: 9 }, 'publier'],
    [{ etat: 'a_recuperer', aRecuperer: 6 }, 'telecharger'],
    [{ etat: 'recuperer_puis_publier', aRecuperer: 6, aPublier: 3 }, 'telecharger'],
    [{ etat: 'conflit', conflits: 2 }, 'choisir'],
    [{ etat: 'a_trancher', conflits: 2 }, 'choisir'],
    [{ etat: 'inconnu' }, 'inconnu'],
    [{ etat: 'a_recuperer', horsOutil: true }, 'inconnu'],
    [{ etat: 'distant', dossier: null }, 'distant'],
    [{ etat: 'dossier_vide' }, 'dossier'],
    [{ etat: 'dossier_absent' }, 'dossier'],
    [{ etat: 'erreur' }, 'erreur'],
    [{ etat: 'nouveau' }, 'nouveau'],
    [{ etat: 'a_jour' }, 'jour'],
  ])('%o donne %s', (partiel, attendu) =>
    expect(situationDe(ligne(partiel), undefined)).toBe(attendu),
  )
  it('garde le dernier état connu pendant une vérification', () => {
    expect(etatConnu(ligne({ etat: 'verification', aPublier: 2 }))).toBe('a_publier')
    expect(etatConnu(ligne({ etat: 'verification', aRecuperer: null }))).toBe('a_recuperer')
    expect(etatConnu(ligne({ etat: 'verification', conflits: 1 }))).toBe('conflit')
    expect(etatConnu(ligne({ etat: 'verification', conflits: 1, baseVersion: null }))).toBe(
      'a_trancher',
    )
    expect(
      etatConnu(ligne({ etat: 'verification', baseVersion: null, versionEnLigne: null })),
    ).toBe('inconnu')
  })
  it('ne dit jamais « à jour » sans comparaison', () => {
    for (const etat of ['a_jour', 'verification'] as const)
      for (const versionEnLigne of [null, 4]) {
        const c = ligne({ etat, baseVersion: null, versionEnLigne })
        expect(etatConnu(c)).toBe('inconnu')
        expect(situationDe(c, undefined)).toBe('inconnu')
        expect(groupeDe(c)).toBe('regler')
      }
  })
  it('une tâche passe avant l’état', () => {
    const c = ligne({ etat: 'a_publier', aPublier: 1 })
    expect(situationDe(c, tache())).toBe('encours')
    expect(situationDe(c, echec('reessayer'))).toBe('echec')
    expect(situationDe(c, tache({ phase: 'annule' }))).toBe('publier')
  })
  it('un échec qui ne se réessaie pas laisse le bouton de l’état', () => {
    const c = ligne({ etat: 'a_recuperer', aRecuperer: 1 })
    expect(situationDe(c, echec('recuperer', 'plus_recent_auteur'))).toBe('telecharger')
    expect(situationDe(ligne({ etat: 'conflit' }), echec('aucune', 'conflit'))).toBe('choisir')
  })
  it('un envoi que Steam ne montre pas encore n’est ni un succès, ni un échec', () => {
    const envoye = { ...echec('ouvrir_page', 'pas_encore_visible'), phase: 'fini' as const }
    expect(situationDe(ligne({ etat: 'a_publier' }), envoye)).toBe('suspens')
  })
})

describe('groupes', () => {
  it('chaque geste a le sien', () => {
    const groupe = (partiel: Partial<Ligne>) => groupeDe(ligne(partiel))
    expect(groupe({})).toBe('jour')
    expect(groupe({ etat: 'a_publier', aPublier: 2 })).toBe('publier')
    expect(groupe({ etat: 'a_recuperer', aRecuperer: 2 })).toBe('telecharger')
    expect(groupe({ etat: 'conflit' })).toBe('choisir')
    expect(groupe({ etat: 'a_trancher', baseVersion: null })).toBe('choisir')
    expect(groupe({ etat: 'distant' })).toBe('loin')
    for (const etat of ['nouveau', 'inconnu', 'erreur', 'dossier_absent', 'dossier_vide'] as const)
      expect(groupe({ etat })).toBe('regler')
    expect(groupe({ etat: 'verification' })).toBe('jour')
  })
  it('« Tout mettre à jour » ne prend que ce qui part sans question', () => {
    expect(lancable(ligne(), 'publier')).toBe('publier')
    expect(lancable(ligne({ peutPublier: false }), 'publier')).toBeNull()
    expect(lancable(ligne(), 'telecharger')).toBe('telecharger')
    expect(lancable(ligne(), 'inconnu')).toBe('verifier')
    for (const situation of ['choisir', 'echec', 'suspens', 'distant', 'nouveau', 'jour'] as const)
      expect(lancable(ligne(), situation)).toBeNull()
  })
})
