import { describe, expect, it } from 'vitest'
import { estDans, memeDossier, nomCourt, nomDuDossier, nomPourWindows, titrePermis } from './chemins'

describe('chemins', () => {
  it('nomDuDossier', () => {
    expect(nomDuDossier('D:\\contents\\Armes\\')).toBe('Armes')
    expect(nomDuDossier('D:/contents/Armes')).toBe('Armes')
  })
  it('memeDossier', () => {
    expect(memeDossier('D:\\Contents\\', 'd:/contents')).toBe(true)
    expect(memeDossier('D:\\contents', 'D:\\contents\\armes')).toBe(false)
  })

  it('estDans', () => {
    expect(estDans('D:\\Contents', 'd:/contents/armes')).toBe(true)
    expect(estDans('D:\\contents', 'D:\\contents')).toBe(true)
    expect(estDans('D:\\contents', 'D:\\contents2\\armes')).toBe(false)
  })
  it('le dossier créé n’est annoncé que si Windows accepte le titre', () => {
    for (const titre of ['Ancienne map', 'Карта 2', 'a', 'Pack v1.2 (été)'])
      expect(nomPourWindows(titre)).toBe(titre)
    for (const titre of [
      '',
      'Map: test',
      'a/b',
      ' Armes',
      'Armes.',
      'CON',
      'com1.txt',
      'a'.repeat(81),
    ])
      expect(nomPourWindows(titre)).toBeNull()
  })
  it('un nom de fichier trop long garde son début et sa fin', () => {
    expect(nomCourt('maps/rp_harbor.bsp')).toBe('rp_harbor.bsp')
    const court = nomCourt(`materials/${'x'.repeat(200)}_final.vtf`)
    expect([...court]).toHaveLength(43)
    expect(court).toMatch(/^x+…x+_final\.vtf$/)
  })
  it('un titre tient dans 128 octets', () => {
    expect(titrePermis('a'.repeat(200))).toHaveLength(128)
    expect(titrePermis('ж'.repeat(200))).toHaveLength(64)
    expect(titrePermis('🚗'.repeat(40))).toBe('🚗'.repeat(32))
  })
})
