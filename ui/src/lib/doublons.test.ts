import { describe, expect, it } from 'vitest'
import { aplatirDoublons, parGenre, regrouperDoublons } from './doublons'
import type { Moteur } from './moteur'
import { RechercheDeDoublons } from './recherche.svelte'
import type { Doublon, Doublons } from './types'

const textures = { item: '1', titre: 'Textures' }
const outils = { item: '2', titre: 'Outils' }
const double = (chemin: string, partiel: Partial<Doublon> = {}): Doublon => ({
  chemin,
  type: 'texture',
  taille: 10,
  groupe: null,
  genre: 'identique',
  enLigne: false,
  ailleurs: [{ ...textures, chemin, taille: 10 }],
  ...partiel,
})
const caisse = (partiel: Partial<Doublon> = {}) =>
  ['dx90.vtx', 'mdl', 'phy', 'vvd'].map((fin) => {
    const chemin = `models/caisse.${fin}`
    return double(chemin, {
      type: 'modele',
      groupe: 'models/caisse',
      ailleurs: fin === 'phy' ? [] : [{ ...outils, chemin, taille: 10 }],
      ...partiel,
    })
  })

describe('la liste', () => {
  it('un modèle fait une seule ligne, lue depuis son .mdl', () => {
    const [asset, ...reste] = regrouperDoublons(caisse())
    expect(reste).toEqual([])
    expect(asset).toMatchObject({ nom: 'caisse', chemin: 'models/caisse.mdl', taille: 40 })
    expect(asset!.fichiers).toHaveLength(4)
    expect(asset!.ailleurs).toHaveLength(1)
    expect(asset!.ailleurs[0]!.chemin).toBe('models/caisse.mdl')
    expect(asset!.ailleurs[0]!.fichiers).toHaveLength(3)
  })
  it('va du plus sûr à retirer au plus délicat', () => {
    const groupes = parGenre(
      regrouperDoublons([
        double('c.vtf', { genre: 'copie' }),
        double('d.vtf', { genre: 'different' }),
        ...caisse(),
        double('a.vtf'),
      ]),
    )
    expect(aplatirDoublons(groupes).map((l) => l.cle)).toEqual([
      'genre:identique',
      'identique:a.vtf',
      'identique:models/caisse',
      'genre:different',
      'different:d.vtf',
      'genre:copie',
      'copie:c.vtf',
    ])
    expect(groupes[0]).toMatchObject({ fichiers: 5, taille: 50 })
  })
})

const reponse = (liste: Doublon[], partiel: Partial<Doublons> = {}): Doublons => ({
  id: '9',
  collection: { item: '7', titre: 'Serveur', contents: 20 },
  proposee: null,
  compares: 19,
  aTelecharger: [],
  illisibles: [],
  verifieLe: 1,
  liste,
  ...partiel,
})

async function chercher(...reponses: Doublons[]) {
  const appels: [string, ...unknown[]][] = []
  const repondre =
    (nom: string) =>
    async (...a: unknown[]) => {
      appels.push([nom, ...a])
      return reponses.length > 1 ? reponses.shift()! : reponses[0]!
    }
  const moteur = {
    doublons: repondre('doublons'),
    reglerCollection: repondre('reglerCollection'),
    retirerDoublons: repondre('retirerDoublons'),
  } as unknown as Moteur
  const recherche = new RechercheDeDoublons('9', () => moteur)
  await recherche.lire()
  return { recherche, appels }
}

describe('ce qu’on retire', () => {
  it('seuls les identiques sont cochés d’avance', async () => {
    const { recherche } = await chercher(
      reponse([
        double('a.vtf'),
        ...caisse(),
        double('d.vtf', { genre: 'different' }),
        double('c.vtf', { genre: 'copie' }),
      ]),
    )
    expect(recherche.coches.map((a) => a.nom)).toEqual(['a.vtf', 'caisse'])
    expect(recherche.fichiers).toBe(5)
    expect(recherche.poids).toBe(50)
  })
  it('un fichier qui n’est plus identique perd sa coche', async () => {
    const { recherche } = await chercher(
      reponse([double('a.vtf')]),
      reponse([double('a.vtf', { genre: 'different' })]),
    )
    recherche.cocher(recherche.coches, true)
    await recherche.lire()
    expect(recherche.fichiers).toBe(0)
  })
  it('envoie tous les fichiers d’un modèle', async () => {
    const { recherche, appels } = await chercher(reponse(caisse({ enLigne: true })), reponse([]))
    await recherche.retirer()
    expect(appels.at(-1)).toEqual(['retirerDoublons', '9', caisse().map((d) => d.chemin)])
    expect(recherche.fait).toEqual({ n: 4, enLigne: true })
  })
  it('une copie n’est pas signalée dans les changements : le jeu ne s’y trompe pas', async () => {
    const { recherche } = await chercher(
      reponse([double('a.vtf'), double('c.vtf', { genre: 'copie' }), ...caisse()]),
    )
    expect([...recherche.signales.keys()].sort()).toEqual([
      'a.vtf',
      ...caisse().map((d) => d.chemin),
    ])
  })
})

describe('la collection', () => {
  it('propose la dernière donnée pour un autre Content', async () => {
    const proposee = { item: '7', titre: 'Serveur', contents: 20 }
    const { recherche, appels } = await chercher(
      reponse([], { collection: null, proposee }),
      reponse([]),
    )
    expect(recherche.demande).toBe(true)
    expect(recherche.lien).toContain('?id=7')
    await recherche.donner()
    expect(appels.at(-1)).toEqual(['reglerCollection', '9', '7'])
    expect(recherche.demande).toBe(false)
  })
  it('un champ vidé ne redonne pas la proposition', async () => {
    const proposee = { item: '7', titre: 'Serveur', contents: 20 }
    const { recherche, appels } = await chercher(reponse([], { collection: null, proposee }))
    recherche.ecrire('')
    expect(recherche.proposee).toBeNull()
    await recherche.donner()
    expect(appels).toHaveLength(1)
  })
})
