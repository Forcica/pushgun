import { readFileSync } from 'node:fs'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { langue } from './langue.svelte'
import { boutonDErreur, estDe, phrasesDErreur } from './textes'
import type { ActionErreur, Erreur } from './types'

const contrat = readFileSync(new URL('../../../docs/CONTRAT.md', import.meta.url), 'utf8')
const tableau = contrat.slice(
  contrat.indexOf('| Code | `valeurs`'),
  contrat.indexOf('Un code finit par'),
)
const NOMBRES = ['n', 'version', 'communs', 'total', 'numero', 'essais']
const OCTETS = ['taille', 'surplus', 'manque', 'limite']
const exemple = (nom: string) =>
  OCTETS.includes(nom) ? 4_120_000_000 : NOMBRES.includes(nom) ? 7 : `(${nom})`

const ERREURS: Erreur[] = tableau.split('\n').flatMap((ligne) => {
  const [, codes = '', valeurs = '', action = ''] = ligne.split('|').map((x) => x.trim())
  if (!/^`[a-z]/.test(codes)) return []
  const enTete = [...codes.matchAll(/`([a-z][a-z_]*)`/g)].map((m) => m[1]!)
  const noms = [...valeurs.replace(/\([^)]*\)/g, '').matchAll(/`([a-z]+)`/g)].map((m) => m[1]!)
  return enTete.map((code) => ({
    code,
    valeurs: Object.fromEntries(noms.map((n) => [n, exemple(n)])),
    technique: null,
    chemin: null,
    action: action as ActionErreur,
  }))
})
const erreur = (code: string, partiel: Partial<Erreur> = {}): Erreur => ({
  code,
  valeurs: {},
  technique: null,
  chemin: null,
  action: 'aucune',
  ...partiel,
})
const famille = (nom: string) =>
  ERREURS.filter((e) => estDe(nom, e))
    .map((e) => e.code)
    .sort()

describe('erreurs du contrat', () => {
  it('ont leur phrase, et chaque phrase a son code', () => {
    const { erreur: phrases } = JSON.parse(
      readFileSync(new URL('../../../langues/en/moteur.json', import.meta.url), 'utf8'),
    )
    expect(ERREURS.map((e) => e.code).sort()).toEqual(Object.keys(phrases).sort())
  })

  describe.each(['fr', 'en'])('en %s', (code) => {
    beforeAll(async () => {
      Object.assign(globalThis, { document: { documentElement: {} } })
      await langue.choisir(code)
    })
    it.each(ERREURS.map((e) => [e.code, e] as const))('%s a sa phrase', (_, e) => {
      const { titre, detail } = phrasesDErreur(e)
      for (const texte of [titre, detail]) {
        expect(texte).not.toMatch(/[{}]|undefined|4.?120.?000.?000/)
        expect(texte.length).toBeGreaterThan(5)
      }
      if (e.code !== 'inattendu') expect(titre).not.toBe(phrasesDErreur(erreur('inattendu')).titre)
      for (const [nom, valeur] of Object.entries(e.valeurs))
        if (typeof valeur === 'string') expect(`${titre} ${detail}`, nom).toContain(valeur)
    })
  })
})

describe('phrasesDErreur', () => {
  beforeAll(() => langue.choisir('fr'))
  afterAll(() => langue.choisir('en'))

  it('écrit les octets comme des tailles', () => {
    const { detail, titre } = phrasesDErreur(
      erreur('trop_gros', {
        valeurs: { nom: 'Ponts', taille: 4.12e9, surplus: 1.2e8, limite: 4e9 },
      }),
    )
    expect(`${titre} ${detail}`).toContain('4,12\u00a0Go')
    expect(`${titre} ${detail}`).toContain('120\u00a0Mo')
  })
  it('un code inconnu, ou une valeur absente, se montre comme « inattendu »', () => {
    const { titre } = phrasesDErreur(erreur('inattendu'))
    expect(phrasesDErreur(erreur('code_de_demain')).titre).toBe(titre)
    expect(phrasesDErreur(erreur('conflit')).titre).toBe(titre)
  })
  it('dit ce qui est en ligne après une création ou un envoi raté', () => {
    const enLigne = (valeurs: Erreur['valeurs']) =>
      phrasesDErreur(erreur('steam_coupe', { valeurs })).enLigne
    for (const page of ['vide', 'aucune', 'inconnue']) expect(enLigne({ page })).toBeTruthy()
    expect(enLigne({ envoi: 'ancienne' })).toContain('toujours en ligne')
    expect(enLigne({ envoi: 'inconnu' })).toBeTruthy()
    expect(enLigne({})).toBeNull()
    expect(enLigne({ page: 'autre' })).toBeNull()
  })
})

describe('familles', () => {
  it('se reconnaissent au début du code', () => {
    expect(famille('plus_recent')).toEqual([
      'plus_recent',
      'plus_recent_auteur',
      'plus_recent_version',
    ])
    expect(famille('envoi_croise')).toEqual(['envoi_croise', 'envoi_croise_auteur'])
    expect(famille('steam_acces')).toEqual([
      'steam_acces',
      'steam_acces_fiche',
      'steam_acces_lecture',
    ])
    expect(famille('discord')).toEqual(['discord_echec', 'discord_essai', 'discord_refus'])
    expect(famille('conflit')).toEqual(['conflit'])
    expect(famille('lien_douteux')).toEqual(['lien_douteux'])
  })
  it('ne se trompent pas de mot', () => {
    expect(estDe('lien', erreur('lien_douteux'))).toBe(true)
    expect(estDe('steam', erreur('steamer'))).toBe(false)
  })
  it('chaque action a son bouton, sauf celles que l’écran propose déjà', () => {
    const boutons = new Map(ERREURS.map((e) => [e.action, boutonDErreur(e) !== null]))
    expect(Object.fromEntries(boutons)).toEqual({
      choisir_dossier: true,
      ouvrir_dossier: true,
      ouvrir_page: true,
      ouvrir_steam: true,
      recuperer: false,
      reessayer: false,
      aucune: false,
    })
  })
})
