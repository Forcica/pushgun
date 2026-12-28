import { dossierParent, nomDuDossier } from './chemins'
import { cheminLisible, lisible } from './lisible'
import { comparerNoms, type ANommer, type Nom } from './noms'
import type { Content, EtatContent, LienPropose } from './types'

export interface Ligne extends Omit<Content, 'etat'>, Nom {
  etat: EtatContent | 'nouveau'
  complet: string
  cherche: string
  lien: LienPropose | null
}

export type LigneSansNom = Omit<Ligne, keyof Nom>

export function sansAccent(texte: string): string {
  return texte
    .trim()
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
}

export function ligneDuContent(c: Content): LigneSansNom {
  const complet = c.dossierNom ? cheminLisible(c.dossierNom) : lisible(c.nom)
  return {
    ...c,
    complet,
    cherche: sansAccent(`${complet} ${c.nom} ${c.titreWorkshop}`),
    lien: null,
  }
}

const cleDuDossier = (chemin: string) => `dossier:${chemin}`

export function ligneDuDossier(lien: LienPropose): LigneSansNom {
  const complet = cheminLisible(lien.nom || nomDuDossier(lien.dossier!))
  return {
    id: cleDuDossier(lien.dossier!),
    complet,
    cherche: sansAccent(complet),
    titreWorkshop: '',
    dossier: lien.dossier!,
    dossierNom: nomDuDossier(lien.dossier!),
    image: null,
    etat: 'nouveau',
    aPublier: 0,
    decoches: 0,
    aRecuperer: 0,
    conflits: 0,
    conseil: null,
    raisonConseil: null,
    aTelecharger: 0,
    baseVersion: null,
    versionEnLigne: null,
    auteur: null,
    date: null,
    modifieIci: null,
    vignettes: [],
    horsOutil: false,
    taille: lien.taille ?? 0,
    fichiers: lien.fichiers ?? 0,
    peutPublier: true,
    erreur: null,
    lien,
  }
}

export const aNommer = (c: LigneSansNom): ANommer => ({
  id: c.id,
  complet: c.complet,
  ici: c.dossier !== null,
  autrement: [
    lisible(c.titreWorkshop),
    c.dossier ? cheminLisible(dossierParent(c.dossier)) : '',
    c.id,
  ],
})

export const initiale = (nom: string) =>
  (/[\p{L}\p{N}]/u.exec(nom)?.[0] ?? [...nom.trim()][0] ?? '?').toUpperCase()

export function parRessemblance<T extends { complet: string; date: number | null }>(
  contents: T[],
  dossier: string,
): T[] {
  const mots = (texte: string) =>
    new Set(
      sansAccent(texte)
        .split(/[^\p{L}\p{N}]+/u)
        .filter((mot) => mot.length > 1),
    )
  const cherches = mots(nomDuDossier(dossier))
  const communs = new Map(
    contents.map((c) => [c, [...mots(c.complet)].filter((mot) => cherches.has(mot)).length]),
  )
  return contents.toSorted(
    (a, b) =>
      communs.get(b)! - communs.get(a)! ||
      (b.date ?? 0) - (a.date ?? 0) ||
      comparerNoms(a.complet, b.complet),
  )
}
