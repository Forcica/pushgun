import { describe, expect, it } from 'vitest'
import {
  aplatir,
  comparerCotes,
  enChoix,
  estCoche,
  etatCase,
  parType,
  regrouper,
  seul,
} from './assets'
import { ChoixDuContent } from './choix.svelte'
import { comparerTextes, toutEn } from './diff'
import { parChemin, trierElements } from './tri'
import type { Changement, Changements, Genre } from './types'

const change = (
  chemin: string,
  genre: Genre = 'modifie',
  partiel: Partial<Changement> = {},
): Changement => ({
  chemin,
  type: 'texture',
  genre,
  taille: 10,
  tailleAvant: genre === 'ajoute' ? null : 20,
  coche: genre !== 'supprime',
  conflit: false,
  conseil: null,
  exclu: false,
  date: 100,
  empreinte: 'a',
  groupe: null,
  ...partiel,
})
const modele = (partiel: Partial<Changement> = {}) =>
  ['.mdl', '.vvd', '.phy', '.dx90.vtx'].map((fin) =>
    change(`models/phare${fin}`, 'ajoute', { type: 'modele', groupe: 'models/phare', ...partiel }),
  )

describe('assets', () => {
  it('un modèle fait une seule ligne', () => {
    const [asset, ...reste] = regrouper(modele())
    expect(reste).toEqual([])
    expect(asset).toMatchObject({
      nom: 'phare',
      chemin: 'models/phare.mdl',
      taille: 40,
      genre: 'ajoute',
    })
  })
  it('un type entier par ligne, les suppressions à la fin', () => {
    const elements = regrouper([
      change('sound/a.wav', 'ajoute', { type: 'son' }),
      change('materials/a.vtf', 'supprime'),
      change('materials/z.vtf', 'modifie'),
      change('materials/b.vtf', 'ajoute'),
      ...modele(),
    ]).map(seul)
    const groupes = parType(trierElements(parChemin(elements), 'type'))
    expect(aplatir(groupes).map((l) => l.cle)).toEqual([
      'type:texture',
      'materials/z.vtf',
      'materials/b.vtf',
      'materials/a.vtf',
      'type:modele',
      'models/phare',
      'type:son',
      'sound/a.wav',
    ])
    expect(groupes[0]).toMatchObject({ fichiers: 3, taille: 40 })
    expect(groupes[1]).toMatchObject({ fichiers: 4 })
  })
  it('une case à moitié cochée le montre', () => {
    const [a, b] = [change('a'), change('b', 'supprime')]
    const etats = [[a], [b], [a, b]].map((x) => etatCase(x, estCoche))
    expect(etats).toEqual([true, false, 'mixed'])
  })
})

const enConflit = (chemin: string, genre?: Genre, empreinte = 'a') =>
  change(chemin, genre, { conflit: true, empreinte })
const cotes = (dossier: Changement[], workshop: Changement[]): Changements => ({
  id: '1',
  dossier,
  workshop,
  noteProposee: '',
})

describe('deux versions', () => {
  it('dit ce qui s’est passé de chaque côté', () => {
    const cas = (d: Changement[], w: Changement[], trancher = false) =>
      comparerCotes(cotes(d, w), trancher).map((x) => x.cas)
    expect(cas([enConflit('a')], [enConflit('a')])).toEqual(['conflit'])
    expect(cas([enConflit('a')], [enConflit('a', 'supprime')])).toEqual(['supprime_en_ligne'])
    expect(cas([enConflit('a', 'supprime')], [enConflit('a')])).toEqual(['supprime_chez_moi'])
    expect(cas([enConflit('a', 'ajoute')], [], true)).toEqual(['seul_chez_moi'])
    expect(cas([enConflit('a', 'supprime')], [], true)).toEqual(['seul_en_ligne'])
    expect(cas([change('a', 'ajoute')], [], true)).toEqual([])
    expect(cas([change('a')], [change('b')])).toEqual([])
  })
  it('un modèle se choisit en entier', () => {
    const differences = comparerCotes(
      cotes(modele({ conflit: true }).slice(0, 1), modele({ conflit: true }).slice(1)),
      false,
    )
    expect(differences).toHaveLength(1)
    expect(enChoix(differences, () => 'leur').map((c) => c.chemin)).toHaveLength(4)
  })
})

describe('choix', () => {
  const lu = (empreintes: [string, string][]) =>
    cotes(
      empreintes.map(([mien], i) => enConflit(`f${i}`, 'modifie', mien)),
      empreintes.map(([, leur], i) => enConflit(`f${i}`, 'modifie', leur)),
    )
  function choisis() {
    const choix = new ChoixDuContent()
    choix.relire(
      lu([
        ['a', 'a'],
        ['b', 'b'],
      ]),
      '4',
      false,
    )
    for (const d of choix.differences) choix.choisir(d, 'mien')
    return choix
  }
  it('ne comptent comme gardés que des fichiers encore là', () => {
    const choix = new ChoixDuContent()
    choix.relire(
      cotes(
        [enConflit('a'), enConflit('b', 'supprime'), enConflit('c')],
        [enConflit('a'), enConflit('b'), enConflit('c')],
      ),
      '4',
      false,
    )
    const garder = { a: 'mien', b: 'mien', c: 'leur' } as const
    for (const d of choix.differences) choix.choisir(d, garder[d.cle as 'a'])
    expect(choix.gardes.map((d) => d.cle)).toEqual(['a'])
  })
  it('restent quand rien n’a changé', () => {
    const choix = choisis()
    expect(
      choix.relire(
        lu([
          ['a', 'a'],
          ['b', 'b'],
        ]),
        '4',
        false,
      ),
    ).toBe(true)
    expect(choix.restants).toEqual([])
    expect(choix.avis).toBeNull()
    expect(choix.resultat()).toEqual([
      { chemin: 'f0', garder: 'mien' },
      { chemin: 'f1', garder: 'mien' },
    ])
  })
  it('s’effacent si l’empreinte change, et l’écran le dit', () => {
    const choix = choisis()
    expect(
      choix.relire(
        lu([
          ['a', 'a'],
          ['neuf', 'b'],
        ]),
        '4',
        false,
      ),
    ).toBe(false)
    expect(choix.restants.map((d) => d.cle)).toEqual(['f1'])
    expect(choix.avis).toMatchObject({ noms: ['f1'], ou: 'dossier' })
    choix.choisir(choix.restants[0]!, 'leur')
    expect(choix.avis).toBeNull()
  })
  it('disent quand c’est la version en ligne qui a changé', () => {
    const choix = choisis()
    choix.relire(
      lu([
        ['a', 'neuf'],
        ['b', 'b'],
      ]),
      '5',
      false,
    )
    expect(choix.avis).toMatchObject({ noms: ['f0'], ou: 'ligne' })
  })
  it('oublient un fichier qui n’est plus à choisir', () => {
    const choix = choisis()
    expect(choix.relire(lu([['a', 'a']]), '4', false)).toBe(true)
    expect(choix.resultat()).toHaveLength(1)
  })
})

describe('lignes changées', () => {
  const ecrire = (avant: string, apres: string) =>
    comparerTextes(avant, apres).map((l) => l.signe + l.texte)
  it('garde ce qui est commun', () => {
    expect(ecrire('a\nb\nc', 'a\nx\nc\nd')).toEqual([' a', '-b', '+x', ' c', '+d'])
    expect(ecrire('a\r\nb', 'a\nb')).toEqual([' a', ' b'])
  })
  it('numérote la nouvelle version', () => {
    expect(comparerTextes('a\nb', 'a\nc').map((l) => l.numero)).toEqual([1, null, 2])
    expect(toutEn('a\nb', '+').map((l) => l.numero)).toEqual([1, 2])
  })
  it('ne bloque pas sur deux grands textes sans rapport', () => {
    const long = (mot: string) => Array.from({ length: 5000 }, (_, i) => `${mot} ${i}`).join('\n')
    const debut = performance.now()
    expect(comparerTextes(long('a'), long('b'))).toHaveLength(10_000)
    expect(performance.now() - debut).toBeLessThan(1000)
  })
})

describe('première comparaison', () => {
  const avec = (conseils: ('mien' | 'leur' | null)[]) => {
    const choix = new ChoixDuContent()
    const cote = (genre: Genre) =>
      conseils.map((conseil, i) => change(`f${i}`, genre, { conflit: true, conseil }))
    choix.relire(cotes(cote('modifie'), cote('modifie')), '4', true)
    return choix
  }
  it('le même conseil pour tous, un par fichier, ou aucun s’il en manque un', () => {
    expect(avec(['mien', 'mien']).conseil).toBe('mien')
    expect(avec(['leur', 'leur']).conseil).toBe('leur')
    expect(avec(['mien', 'leur']).conseil).toBe('recents')
    expect(avec(['mien', null]).conseil).toBeNull()
    expect(avec([]).conseil).toBeNull()
  })
  it('suivre le conseil répond pour chaque fichier', () => {
    const choix = avec(['mien', 'leur'])
    expect(choix.intact).toBe(true)
    expect(choix.suivreLeConseil(choix.differences)).toBe(true)
    expect(choix.intact).toBe(false)
    expect(choix.resultat()).toEqual([
      { chemin: 'f0', garder: 'mien' },
      { chemin: 'f1', garder: 'leur' },
    ])
  })
  it('un fichier changé depuis l’affichage n’est pas gardé sans être revu', () => {
    const choix = avec(['mien', 'mien'])
    const vues = choix.differences
    const cote = (empreinte: string) =>
      ['a', empreinte].map((e, i) =>
        change(`f${i}`, 'modifie', { conflit: true, conseil: 'mien', empreinte: e }),
      )
    choix.relire(cotes(cote('b'), cote('b')), '4', true)
    expect(choix.suivreLeConseil(vues)).toBe(false)
    expect(choix.restants).toHaveLength(2)
    expect(choix.avis!.noms).toEqual(['f1'])
  })
  it('un modèle n’a qu’un conseil', () => {
    const dates = { conflit: true, conseil: 'mien' as const }
    const [phare] = comparerCotes(cotes(modele(dates), modele(dates)), true)
    expect(phare!.conseil).toBe('mien')
  })
})
