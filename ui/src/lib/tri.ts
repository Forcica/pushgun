import { TYPES, type Element } from './assets'
import type { Ligne } from './lignes'
import { comparerNoms } from './noms'

// ─── Contents ────────────────────────────────────────────────────────────────────────────────────

const TRIS = ['recents', 'modifies', 'nom', 'numero', 'taille', 'nombre'] as const
export type Tri = (typeof TRIS)[number]

const parNom = (a: Ligne, b: Ligne) =>
  comparerNoms(a.nom, b.nom) || comparerNoms(a.complet, b.complet)
const parNumero = (a: Ligne, b: Ligne) =>
  Number(!a.debut) - Number(!b.debut) || comparerNoms(a.debut ?? '', b.debut ?? '') || parNom(a, b)

export const trisPour = (contents: Ligne[]): Tri[] =>
  TRIS.filter((tri) => tri !== 'numero' || contents.some((c) => c.debut))

const VALEURS: Record<Exclude<Tri, 'nom' | 'numero'>, (c: Ligne) => number | null> = {
  recents: (c) => c.date,
  modifies: (c) => c.modifieIci,
  taille: (c) => c.taille,
  nombre: (c) => c.aPublier + (c.aRecuperer ?? 0),
}
export function trierContents(contents: Ligne[], tri: Tri): Ligne[] {
  if (tri === 'nom') return contents.toSorted(parNom)
  if (tri === 'numero') return contents.toSorted(parNumero)
  const valeur = VALEURS[tri]
  return contents.toSorted((a, b) => (valeur(b) ?? -1) - (valeur(a) ?? -1) || parNom(a, b))
}

// ─── Fichiers ────────────────────────────────────────────────────────────────────────────────────

export const TRIS_DE_FICHIERS = ['type', 'nom', 'taille', 'etat'] as const
export type TriDeFichiers = (typeof TRIS_DE_FICHIERS)[number]

const RANGS = { modifie: 1, ajoute: 2, supprime: 3 }
const rangDEtat = (e: Element) => (e.difference ? 0 : RANGS[e.genre])
const rangDeType = new Map(TYPES.map((type, i) => [type, i]))

export const parChemin = (elements: Element[]): Element[] =>
  elements.toSorted((a, b) => comparerNoms(a.cle, b.cle))

const TRIEURS: Record<TriDeFichiers, (a: Element, b: Element) => number> = {
  type: (a, b) => rangDeType.get(a.type)! - rangDeType.get(b.type)! || rangDEtat(a) - rangDEtat(b),
  nom: (a, b) => comparerNoms(a.nom, b.nom),
  taille: (a, b) => b.taille - a.taille,
  etat: (a, b) => rangDEtat(a) - rangDEtat(b),
}
export const trierElements = (enOrdreDeChemin: Element[], tri: TriDeFichiers): Element[] =>
  enOrdreDeChemin.toSorted(TRIEURS[tri])
