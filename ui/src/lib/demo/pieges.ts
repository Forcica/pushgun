import type { Changement } from '../types'
import { MOI, dossierDe } from './donnees'
import { PANNES } from './erreurs'
import type { FicheDemo } from './fiche'

const RETOURNE = '\u202e'
export const piege = (texte: string) => texte.replace(/(?=.{3}$)/s, RETOURNE)
export const cheminPiege = (chemin: string) => chemin.replace(/(?=[^/]{2}(\.\w+)+$)/, RETOURNE)
export function pieger(x: Pick<Changement, 'chemin' | 'groupe'>) {
  x.chemin = cheminPiege(x.chemin)
  x.groupe &&= cheminPiege(`${x.groupe}.mdl`).slice(0, -4)
}

export function retourner(f: FicheDemo) {
  const nom = piege(f.c.nom)
  Object.assign(f.c, { nom, titreWorkshop: nom, dossier: f.c.dossier && piege(f.c.dossier) })
  if (f.c.auteur && f.c.auteur !== MOI) f.c.auteur = piege(f.c.auteur)
  f.page.titre = nom
  f.note = piege(f.note)
  for (const v of f.versions) {
    v.note = piege(v.note)
    if (v.auteur !== MOI) v.auteur = piege(v.auteur)
  }
  for (const x of new Set([...f.dossier, ...f.workshop])) pieger(x)
  const { interdits, horsListe } = f.rapport
  if (interdits)
    f.rapport.interdits = interdits.map((x) => ({ ...x, chemin: cheminPiege(x.chemin) }))
  if (horsListe) f.rapport.horsListe = horsListe.map(cheminPiege)
  if (f.c.erreur?.chemin) f.c.erreur = { ...f.c.erreur, chemin: cheminPiege(f.c.erreur.chemin) }
}

export function abimer(fiches: FicheDemo[]) {
  const long = 'Citron'.repeat(70)
  const dates = [0, null, undefined, -1, 9e14, 1.7e12, Number.NaN, 4_102_444_800] as number[]
  for (const [i, f] of fiches.entries()) {
    const date = dates[i % dates.length]!
    f.c.date = f.page.majLe = f.page.creeLe = date
    f.note = long
    for (const v of f.versions) Object.assign(v, { date, note: long })
    for (const x of f.dossier) x.date = date
  }
  fiches[4]!.c.nom = fiches[4]!.page.titre = long
  fiches[4]!.c.dossier = dossierDe('Citron'.repeat(40))
  Object.assign(fiches[5]!.c, { etat: 'erreur', erreur: PANNES.inattendu(long) })
}
