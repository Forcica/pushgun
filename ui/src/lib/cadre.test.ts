import { describe, expect, it } from 'vitest'
import { cadrer, cadrerDeux } from './cadre'

const taille = (largeur: number, hauteur = largeur) => ({ largeur, hauteur })
const place = taille(740, 780)

describe('une texture dans sa place', () => {
  it('la remplit, si presque rien n’est caché', () => {
    expect(cadrer(taille(2048), place)).toEqual({
      ...taille(780),
      nette: false,
    })
    expect(cadrer(taille(2048), taille(408, 520))).toMatchObject(taille(520))
  })
  it('se montre en entier si elle est très large', () => {
    expect(cadrer(taille(2048, 512), place)).toMatchObject(taille(740, 185))
  })
  it('n’est pas étirée sans fin', () => {
    expect(cadrer(taille(256), place)).toEqual({
      ...taille(512),
      nette: false,
    })
  })
  it('garde des pixels nets quand elle est minuscule', () => {
    expect(cadrer(taille(16), place)).toEqual({ ...taille(384), nette: true })
    expect(cadrer(taille(100, 50), place)).toEqual({
      ...taille(300, 150),
      nette: true,
    })
    expect(cadrer(taille(64), taille(300))).toEqual({
      ...taille(256),
      nette: true,
    })
  })
})

describe('deux versions', () => {
  it('de même forme, elles se superposent', () => {
    const [a, b] = cadrerDeux(taille(2048), taille(512), place)
    expect([a.largeur, a.hauteur]).toEqual([b.largeur, b.hauteur])
  })
  it('de formes différentes, chacune se voit en entier', () => {
    const [a, b] = cadrerDeux(taille(2048, 512), taille(1024), place)
    expect([a, b]).toMatchObject([taille(740, 185), taille(740)])
  })
})
