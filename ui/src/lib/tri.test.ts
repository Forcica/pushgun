import { describe, expect, it } from 'vitest'
import { seul, type Asset } from './assets'
import type { Ligne } from './lignes'
import {
  parChemin,
  trierContents,
  trierElements,
  trisPour,
  type Tri,
  type TriDeFichiers,
} from './tri'

const content = (complet: string, partiel: Partial<Ligne> = {}) =>
  ({
    nom: complet,
    complet,
    debut: null,
    date: null,
    modifieIci: null,
    taille: 0,
    aPublier: 0,
    aRecuperer: 0,
    ...partiel,
  }) as Ligne
const noms = (liste: Ligne[], tri: Tri) => trierContents(liste, tri).map((c) => c.nom)

describe('l’ordre des Contents', () => {
  const liste = [
    content('Armes', { date: 10, modifieIci: 50, taille: 3, aPublier: 1 }),
    content('Zombies', { date: 30, taille: 9, aPublier: 2, aRecuperer: 4 }),
    content('Map 10', { date: null, modifieIci: 90, taille: 5 }),
    content('Map 2', { date: 20, modifieIci: 70, taille: 1, aRecuperer: null }),
  ]
  it('suit ce que l’on demande, l’inconnu à la fin', () => {
    expect(noms(liste, 'recents')).toEqual(['Zombies', 'Map 2', 'Armes', 'Map 10'])
    expect(noms(liste, 'modifies')).toEqual(['Map 10', 'Map 2', 'Armes', 'Zombies'])
    expect(noms(liste, 'nom')).toEqual(['Armes', 'Map 2', 'Map 10', 'Zombies'])
    expect(noms(liste, 'taille')).toEqual(['Zombies', 'Map 10', 'Armes', 'Map 2'])
    expect(noms(liste, 'nombre')).toEqual(['Zombies', 'Armes', 'Map 2', 'Map 10'])
  })
  it('« Nom » lit le nom affiché, « Numéro » son début', () => {
    const numerotes = [
      content('Pack-10-Armes', { nom: 'Armes', debut: 'Pack-10' }),
      content('Pack-2-Zombies', { nom: 'Zombies', debut: 'Pack-2' }),
      content('Mobilier'),
    ]
    expect(noms(numerotes, 'nom')).toEqual(['Armes', 'Mobilier', 'Zombies'])
    expect(noms(numerotes, 'numero')).toEqual(['Zombies', 'Armes', 'Mobilier'])
    expect(trisPour(numerotes)).toContain('numero')
    expect(trisPour(liste)).not.toContain('numero')
  })
})

describe('l’ordre des fichiers', () => {
  const fichier = (nom: string, partiel: Partial<Asset>) =>
    seul({
      cle: `x/${nom}`,
      nom,
      type: 'texture',
      genre: 'ajoute',
      taille: 1,
      ...partiel,
    } as Asset)
  const liste = [
    fichier('b.wav', { type: 'son', taille: 5 }),
    fichier('a10.vtf', { genre: 'supprime', taille: 9 }),
    fichier('a2.vtf', { genre: 'modifie', taille: 2 }),
    fichier('c.vtf', { taille: 3 }),
  ]
  const tries = (tri: TriDeFichiers) => trierElements(parChemin(liste), tri).map((e) => e.nom)
  it('suit ce que l’on demande', () => {
    expect(tries('type')).toEqual(['a2.vtf', 'c.vtf', 'a10.vtf', 'b.wav'])
    expect(tries('nom')).toEqual(['a2.vtf', 'a10.vtf', 'b.wav', 'c.vtf'])
    expect(tries('taille')).toEqual(['a10.vtf', 'b.wav', 'c.vtf', 'a2.vtf'])
    expect(tries('etat')).toEqual(['a2.vtf', 'b.wav', 'c.vtf', 'a10.vtf'])
  })
})
