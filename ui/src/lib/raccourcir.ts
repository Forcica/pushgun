let pinceau: CanvasRenderingContext2D | null = null

export function mesureur(noeud: Element): (texte: string) => number {
  const { font } = getComputedStyle(noeud)
  return (texte) => {
    pinceau ??= document.createElement('canvas').getContext('2d')!
    if (pinceau.font !== font) pinceau.font = font
    return pinceau.measureText(texte).width
  }
}

export function raccourcir(
  texte: string,
  place: number,
  mesurer: (texte: string) => number,
): string {
  if (mesurer(texte) <= place) return texte
  const lettres = [...texte]
  let bas = 0
  let haut = lettres.length
  while (bas < haut) {
    const milieu = (bas + haut + 1) >> 1
    if (mesurer(`${lettres.slice(0, milieu).join('')}…`) <= place) bas = milieu
    else haut = milieu - 1
  }
  return bas ? `${lettres.slice(0, bas).join('')}…` : ''
}
