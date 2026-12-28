import { describe, expect, it } from 'vitest'
import { initiale, parRessemblance } from './lignes'

describe('lignes', () => {
  it('initiale', () => {
    expect(initiale('Map gm_canyon')).toBe('M')
    expect(initiale('« Armes »')).toBe('A')
    expect(initiale('épées')).toBe('É')
    expect(initiale('🚗 Garage')).toBe('G')
    expect(initiale('🚗')).toBe('🚗')
    expect(initiale('')).toBe('?')
  })
  it('les titres qui ressemblent au dossier viennent d’abord', () => {
    const noms = [
      { complet: 'Mobilier', date: 9 },
      { complet: 'Armes, version 2024', date: 1 },
      { complet: 'Map', date: 10 },
    ]
    expect(parRessemblance(noms, 'D:\\contents\\armes_2024').map((c) => c.complet)).toEqual([
      'Armes, version 2024',
      'Map',
      'Mobilier',
    ])
  })
})
