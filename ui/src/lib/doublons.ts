import { TYPES } from './assets'
import { cheminLisible } from './lisible'
import type { Doublon, GenreDeDoublon, Id, TypeAsset } from './types'

export const GENRES_DE_DOUBLON: GenreDeDoublon[] = ['identique', 'different', 'copie']

export interface AssetEnDouble {
  cle: string
  nom: string
  chemin: string
  type: TypeAsset
  modele: boolean
  genre: GenreDeDoublon
  fichiers: Doublon[]
  taille: number
  enLigne: boolean
  ailleurs: {
    item: Id
    titre: string
    chemin: string
    fichiers: { chemin: string; taille: number }[]
  }[]
}

export interface GroupeDeDoublons {
  genre: GenreDeDoublon
  assets: AssetEnDouble[]
  fichiers: number
  taille: number
}

export type LigneDeDoublons =
  | { sorte: 'genre'; cle: string; groupe: GroupeDeDoublons }
  | { sorte: 'asset'; cle: string; asset: AssetEnDouble }

const nomDe = (chemin: string) => cheminLisible(chemin.slice(chemin.lastIndexOf('/') + 1))
const somme = <T>(liste: T[], lire: (x: T) => number) => liste.reduce((n, x) => n + lire(x), 0)

function creer(fichiers: Doublon[]): AssetEnDouble {
  const { genre, groupe, type } = fichiers[0]!
  const chemin = groupe === null ? fichiers[0]!.chemin : `${groupe}.mdl`
  const autres = new Map<Id, AssetEnDouble['ailleurs'][number]>()
  for (const f of fichiers)
    for (const a of f.ailleurs) {
      const connu = autres.get(a.item)
      if (!connu)
        autres.set(a.item, {
          item: a.item,
          titre: a.titre,
          chemin: a.chemin,
          fichiers: [{ chemin: a.chemin, taille: a.taille }],
        })
      else {
        connu.fichiers.push({ chemin: a.chemin, taille: a.taille })
        if (a.chemin.endsWith('.mdl')) connu.chemin = a.chemin
      }
    }
  return {
    cle: `${genre}:${groupe ?? chemin}`,
    nom: nomDe(groupe ?? chemin),
    chemin,
    type: groupe === null ? type : 'modele',
    modele: groupe !== null,
    genre,
    fichiers,
    taille: somme(fichiers, (f) => f.taille),
    enLigne: fichiers.some((f) => f.enLigne),
    ailleurs: [...autres.values()],
  }
}

export function regrouperDoublons(liste: Doublon[]): AssetEnDouble[] {
  const tables = new Map<string, Doublon[]>()
  for (const d of liste) {
    const cle = `${d.genre}:${d.groupe ?? d.chemin}`
    const connus = tables.get(cle)
    if (connus) connus.push(d)
    else tables.set(cle, [d])
  }
  return [...tables.values()].map(creer)
}

export function parGenre(assets: AssetEnDouble[]): GroupeDeDoublons[] {
  const rang = (a: AssetEnDouble) => TYPES.indexOf(a.type)
  return GENRES_DE_DOUBLON.flatMap((genre) => {
    const siens = assets
      .filter((a) => a.genre === genre)
      .sort((a, b) => rang(a) - rang(b) || (a.chemin < b.chemin ? -1 : 1))
    if (!siens.length) return []
    return {
      genre,
      assets: siens,
      fichiers: somme(siens, (a) => a.fichiers.length),
      taille: somme(siens, (a) => a.taille),
    }
  })
}

export const aplatirDoublons = (groupes: GroupeDeDoublons[]): LigneDeDoublons[] =>
  groupes.flatMap((groupe): LigneDeDoublons[] => [
    { sorte: 'genre', cle: `genre:${groupe.genre}`, groupe },
    ...groupe.assets.map((asset) => ({ sorte: 'asset' as const, cle: asset.cle, asset })),
  ])

export const adresseDe = (item: Id) =>
  `https://steamcommunity.com/sharedfiles/filedetails/?id=${item}`
