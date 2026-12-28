import { describe, expect, it } from 'vitest'
import { comparerNoms, nommer, type ANommer } from './noms'

const dossier = (complet: string, partiel: Partial<ANommer> = {}): ANommer => ({
  id: complet,
  complet,
  ici: true,
  autrement: ['', '', complet],
  ...partiel,
})
const noms = (liste: ANommer[]) =>
  [...nommer(liste).values()].map(({ nom, debut }) => (debut ? `${debut} | ${nom}` : nom))

describe('le nom d’un Content', () => {
  it('perd le début que presque tous ont', () => {
    expect(
      noms(['Pack-9-Epees', 'Pack-22-Vieux-Port', 'Pack 7 Sons', 'Zombies'].map((x) => dossier(x))),
    ).toEqual(['Pack-9 | Epees', 'Pack-22 | Vieux-Port', 'Pack 7 | Sons', 'Zombies'])
  })
  it('reste entier s’il est le seul à en avoir un', () => {
    expect(noms([dossier('Pack-9-Epees')])).toEqual(['Pack-9-Epees'])
    expect(noms(['Pack-9-Epees', 'Zombies', 'Mobilier'].map((x) => dossier(x)))).toEqual([
      'Pack-9-Epees',
      'Zombies',
      'Mobilier',
    ])
  })
  it('ne coupe ni un mot sans numéro, ni un nom sans suite', () => {
    const liste = ['Map rp_harbor', 'Map gm_canyon', 'Map 1', 'Map 2', 'Pack-3-2024']
    expect(noms(liste.map((x) => dossier(x)))).toEqual(liste)
  })
  it('ne compte que les dossiers de ce PC, et sert aussi aux autres', () => {
    const loin = Array.from({ length: 9 }, (_, i) =>
      dossier(`Titre ${'abcdefghi'[i]}`, { ici: false }),
    )
    expect(
      noms([
        dossier('Pack-1-Armes'),
        dossier('Pack-2-Sons'),
        dossier('pack-3-Port', { ici: false }),
        ...loin,
      ]).slice(0, 3),
    ).toEqual(['Pack-1 | Armes', 'Pack-2 | Sons', 'pack-3 | Port'])
  })
  it('n’est jamais celui d’un autre', () => {
    expect(noms(['Pack-1-Armes', 'Pack-2-armes', 'Pack-3-Sons'].map((x) => dossier(x)))).toEqual([
      'Pack-1-Armes',
      'Pack-2-armes',
      'Pack-3 | Sons',
    ])
    const armes = (id: string, titre: string, parent: string) =>
      dossier('Armes', { id, autrement: [titre, parent, id] })
    expect(noms([armes('1', 'Épées', 'a'), armes('2', 'Haches', 'a')])).toEqual([
      'Armes (Épées)',
      'Armes (Haches)',
    ])
    expect(noms([armes('1', 'Armes', 'a'), armes('2', 'Haches', 'a')])).toEqual([
      'Armes',
      'Armes (Haches)',
    ])
    expect(noms([armes('1', 'Armes', 'a'), armes('2', 'Armes', 'b')])).toEqual([
      'Armes (a)',
      'Armes (b)',
    ])
    expect(noms([armes('1', '', 'a'), armes('2', 'Armes', 'a')])).toEqual([
      'Armes (1)',
      'Armes (2)',
    ])
  })
  it('se range avec 2 avant 10', () => {
    expect(['Pack-10', 'pack-2', 'Pack-1'].sort(comparerNoms)).toEqual([
      'Pack-1',
      'pack-2',
      'Pack-10',
    ])
  })
})
