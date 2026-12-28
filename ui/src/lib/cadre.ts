export interface Dimensions {
  largeur: number
  hauteur: number
}
export interface Cadre extends Dimensions {
  nette: boolean
}

const PETITE = 128
const PLACE_D_UNE_PETITE = 384
const AGRANDIE = 2
const ROGNEE = 0.25

export function cadrer(image: Dimensions, place: Dimensions, entiere = false): Cadre {
  const cote = Math.max(image.largeur, image.hauteur)
  const rapports = [place.largeur / image.largeur, place.hauteur / image.hauteur]
  const tenir = Math.min(...rapports)
  const remplir = Math.max(...rapports)
  const agrandir = (fois: number, nette: boolean): Cadre => ({
    largeur: Math.round(image.largeur * fois),
    hauteur: Math.round(image.hauteur * fois),
    nette,
  })
  if (cote <= PETITE)
    return agrandir(Math.max(1, Math.floor(Math.min(tenir, PLACE_D_UNE_PETITE / cote))), true)
  const fois = !entiere && 1 - tenir / remplir <= ROGNEE ? remplir : tenir
  return agrandir(Math.min(fois, AGRANDIE), false)
}

const memeForme = (a: Dimensions, b: Dimensions) =>
  Math.abs((a.largeur * b.hauteur) / (a.hauteur * b.largeur) - 1) < 0.01

export function cadrerDeux(a: Dimensions, b: Dimensions, place: Dimensions): [Cadre, Cadre] {
  if (!memeForme(a, b)) return [cadrer(a, place, true), cadrer(b, place, true)]
  const grande = a.largeur >= b.largeur ? a : b
  const cadre = cadrer(grande, place)
  const nette = (image: Dimensions) => Math.max(image.largeur, image.hauteur) <= PETITE
  return [
    { ...cadre, nette: nette(a) },
    { ...cadre, nette: nette(b) },
  ]
}
