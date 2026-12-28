import { cheminLisible } from './lisible'
import type { Changement, Changements, Choix, Garder, Genre, TypeAsset } from './types'

export const TYPES: TypeAsset[] = [
  'texture',
  'materiau',
  'modele',
  'son',
  'map',
  'particules',
  'police',
  'autre',
]

export type CasDeChoix =
  'conflit' | 'supprime_en_ligne' | 'supprime_chez_moi' | 'seul_chez_moi' | 'seul_en_ligne'

export interface Asset {
  cle: string
  nom: string
  chemin: string
  type: TypeAsset
  modele: boolean
  changements: Changement[]
  genre: Genre
  taille: number
  date: number | null
}

export interface Difference {
  cle: string
  nom: string
  chemin: string
  type: TypeAsset
  modele: boolean
  chemins: string[]
  cas: CasDeChoix
  mien: Asset | null
  leur: Asset | null
  conseil: Garder | null
}

export type EtatDAsset = Genre | 'choix' | 'choisi'

export type Element = (Asset & { difference: null }) | (Asset & { difference: Difference })

export interface GroupeDAssets {
  type: TypeAsset
  elements: Element[]
  fichiers: number
  taille: number
}

export type LigneDAssets =
  | { sorte: 'type'; cle: string; groupe: GroupeDAssets }
  | { sorte: 'asset'; cle: string; element: Element }

const nomDe = (chemin: string) => cheminLisible(chemin.slice(chemin.lastIndexOf('/') + 1))
const ordre = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0)
const tailleDe = (c: Changement) =>
  c.genre === 'supprime' ? (c.tailleAvant ?? c.taille) : c.taille

function creerAsset(cle: string, modele: boolean, changements: Changement[]): Asset {
  const premier = changements[0]!
  const dates = changements.map((c) => c.date).filter((d) => d !== null)
  return {
    cle,
    nom: nomDe(cle),
    chemin: modele ? `${cle}.mdl` : cle,
    type: modele ? 'modele' : premier.type,
    modele,
    changements,
    genre: changements.every((c) => c.genre === premier.genre) ? premier.genre : 'modifie',
    taille: changements.reduce((total, c) => total + tailleDe(c), 0),
    date: dates.length ? Math.max(...dates) : null,
  }
}

export function tailleAvant({ genre, changements }: Asset): number | null {
  if (genre !== 'modifie') return null
  return changements.reduce((total, c) => total + (c.tailleAvant ?? 0), 0) || null
}

export function regrouper(changements: Changement[]): Asset[] {
  const modeles = new Map<string, Changement[]>()
  const assets: Asset[] = []
  for (const c of changements) {
    if (c.groupe === null) assets.push(creerAsset(c.chemin, false, [c]))
    else {
      const connus = modeles.get(c.groupe)
      if (connus) connus.push(c)
      else modeles.set(c.groupe, [c])
    }
  }
  for (const [groupe, membres] of modeles) assets.push(creerAsset(groupe, true, membres))
  return assets
}

export const seul = (asset: Asset): Element => ({ ...asset, difference: null })

export function aChoisir(difference: Difference): Element {
  const montre =
    difference.leur && difference.leur.genre !== 'supprime' ? difference.leur : difference.mien
  return { ...(montre ?? difference.leur!), cle: difference.cle, difference }
}

export function parType(elements: Element[]): GroupeDAssets[] {
  const table = new Map<TypeAsset, Element[]>()
  for (const e of elements) {
    const connus = table.get(e.type)
    if (connus) connus.push(e)
    else table.set(e.type, [e])
  }
  return TYPES.filter((type) => table.has(type)).map((type) => {
    const contenu = table.get(type)!
    return {
      type,
      elements: contenu,
      fichiers: contenu.reduce((n, e) => n + e.changements.length, 0),
      taille: contenu.reduce((n, e) => n + e.taille, 0),
    }
  })
}

export function aplatir(groupes: GroupeDAssets[]): LigneDAssets[] {
  return groupes.flatMap((groupe): LigneDAssets[] => [
    { sorte: 'type', cle: `type:${groupe.type}`, groupe },
    ...groupe.elements.map((element) => ({ sorte: 'asset' as const, cle: element.cle, element })),
  ])
}

export const estCoche = (c: Changement) => c.coche

export function etatCase<T>(elements: T[], coche: (element: T) => boolean): boolean | 'mixed' {
  const coches = elements.filter(coche).length
  return coches === 0 ? false : coches === elements.length ? true : 'mixed'
}

// ─── Choix ───────────────────────────────────────────────────────────────────────────────────────

function casDe(mien: Genre | null, leur: Genre | null, aTrancher: boolean): CasDeChoix {
  const chezMoi = mien === null ? leur === 'supprime' : mien !== 'supprime'
  const enLigne = leur === null ? mien !== 'ajoute' : leur !== 'supprime'
  if (chezMoi && enLigne) return 'conflit'
  if (chezMoi) return aTrancher ? 'seul_chez_moi' : 'supprime_en_ligne'
  return aTrancher ? 'seul_en_ligne' : 'supprime_chez_moi'
}

export function comparerCotes(changements: Changements, aTrancher: boolean): Difference[] {
  const enTable = (liste: Changement[]) =>
    new Map(regrouper(liste.filter((c) => c.conflit)).map((a) => [a.cle, a]))
  const miens = enTable(changements.dossier)
  const leurs = enTable(changements.workshop ?? [])
  return [...new Set([...miens.keys(), ...leurs.keys()])].sort(ordre).map((cle) => {
    const mien = miens.get(cle) ?? null
    const leur = leurs.get(cle) ?? null
    const { nom, chemin, type, modele } = (mien ?? leur)!
    const tous = [...(mien?.changements ?? []), ...(leur?.changements ?? [])]
    return {
      cle,
      nom,
      chemin,
      type,
      modele,
      chemins: [...new Set(tous.map((c) => c.chemin))],
      cas: casDe(mien?.genre ?? null, leur?.genre ?? null, aTrancher),
      mien,
      leur,
      conseil: tous.find((c) => c.conseil)?.conseil ?? null,
    }
  })
}

export interface ChoixFait {
  garder: Garder
  vu: Difference
  version: string
}

export const remplaceLeMien = ({ mien, leur }: Difference) =>
  mien ? mien.genre !== 'supprime' : leur?.genre !== 'ajoute'

const decrire = (a: Asset | null, lire: (c: Changement) => unknown) =>
  a?.changements.map((c) => [c.chemin, c.genre, c.taille, lire(c)].join(' ')).join('|') ?? ''

export function memeContenu(a: Difference, b: Difference): boolean {
  const empreinte = (c: Changement) => c.empreinte
  return (
    decrire(a.mien, empreinte) === decrire(b.mien, empreinte) &&
    decrire(a.leur, empreinte) === decrire(b.leur, empreinte)
  )
}

export function coteChange(
  avant: Difference,
  apres: Difference,
  memeVersion: boolean,
): 'dossier' | 'ligne' | null {
  if (memeVersion) return 'dossier'
  const date = (c: Changement) => c.date
  return decrire(avant.mien, date) === decrire(apres.mien, date) ? 'ligne' : null
}

export const enChoix = (differences: Difference[], garder: (d: Difference) => Garder): Choix[] =>
  differences.flatMap((d) => d.chemins.map((chemin) => ({ chemin, garder: garder(d) })))
