import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const css = readFileSync(new URL('../styles/couleurs.css', import.meta.url), 'utf8')
const table = Object.fromEntries(
  [...css.matchAll(/--([a-z]+): (#[0-9a-f]{3,6});/g)].map(([, nom, valeur]) => [nom, valeur!]),
)
const composantes = (couleur: string) => {
  const net = couleur.length === 4 ? couleur.replace(/[^#]/g, '$&$&') : couleur
  return [1, 3, 5].map((i) => parseInt(net.slice(i, i + 2), 16) / 255)
}
const lumiere = (couleur: string) => {
  const [r, v, b] = composantes(couleur).map((c) =>
    c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4,
  ) as [number, number, number]
  return 0.2126 * r + 0.7152 * v + 0.0722 * b
}
const contraste = (a: string, b: string) => {
  const [haut, bas] = [lumiere(table[a]!), lumiere(table[b]!)].sort((x, y) => y - x) as [
    number,
    number,
  ]
  return (haut + 0.05) / (bas + 0.05)
}

const FONDS = ['fond', 'milieu', 'toile', 'champ', 'haut', 'choisi']

describe('les couleurs', () => {
  it.each(['texte', 'clair', 'doux', 'vert', 'jaune', 'rouge'])('%s se lit partout', (nom) => {
    for (const fond of FONDS) expect(contraste(nom, fond), fond).toBeGreaterThan(4.5)
  })
  it('le bouton plein, les cases vides et le focus se voient', () => {
    expect(contraste('encre', 'plein')).toBeGreaterThan(7)
    for (const fond of FONDS) {
      expect(contraste('bord', fond), fond).toBeGreaterThan(3)
      expect(contraste('focus', fond), fond).toBeGreaterThan(7)
    }
  })
  it('aucune autre teinte : ni bleu, ni violet', () => {
    const gris = Object.keys(table).filter((nom) => !['vert', 'jaune', 'rouge'].includes(nom))
    for (const nom of gris) {
      const c = composantes(table[nom]!)
      expect(Math.max(...c) - Math.min(...c), nom).toBeLessThan(0.06)
    }
  })
})
