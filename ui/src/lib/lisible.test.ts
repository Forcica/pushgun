import { describe, expect, it } from 'vitest'
import { cheminLisible, codeLisible, lisible } from './lisible'

const RLO = '\u202e'

describe('un nom venu d’ailleurs', () => {
  it('ne retourne pas le texte', () => {
    for (const signe of '\u061c\u200e\u200f\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069') {
      const nomme = `<U+${signe.charCodeAt(0).toString(16).toUpperCase().padStart(4, '0')}>`
      expect(lisible(`Pack${signe} 2`)).toBe('Pack 2')
      expect(cheminLisible(`lua/ami${signe}ftv.exe`)).toBe(`lua/ami${nomme}ftv.exe`)
      expect(codeLisible(`print(1) --${signe}`)).toBe(`print(1) --${nomme}`)
    }
  })

  it('écrit le signe caché d’un chemin, comme le moteur', () => {
    for (const [signe, nomme] of [
      ['\u200b', '<U+200B>'],
      ['\u00ad', '<U+00AD>'],
      ['\ufeff', '<U+FEFF>'],
      ['\u206a', '<U+206A>'],
      ['\u{e0041}', '<U+E0041>'],
      ['\u0085', '<U+0085>'],
      ['\n', '<U+000A>'],
      ['\u200d', '<U+200D>'],
      ['\u3164', '<U+3164>'],
      ['\u00a0', '<U+00A0>'],
    ])
      expect(cheminLisible(`a${signe}b.vtf`)).toBe(`a${nomme}b.vtf`)
  })

  it('garde le reste : accents, autres alphabets, emojis, lignes d’une note', () => {
    for (const texte of [
      'Épées «\u00a0lourdes\u00a0»',
      'مدينة',
      '剣',
      '👨\u200d👩\u200d👧',
      'un\ndeux\ttrois',
    ])
      expect(lisible(texte)).toBe(texte)
    for (const chemin of ['materials/épée 剣.vtf', 'D:\\Mes contents\\مدينة', 'a_🚀-(2).mdl'])
      expect(cheminLisible(chemin)).toBe(chemin)
    expect(codeLisible('\tlocal x = 1')).toBe('\tlocal x = 1')
  })

  it('ne donne jamais le même nom à deux fichiers', () => {
    const noms = [
      'ab',
      'a\u200bb',
      'a\u200cb',
      'a\u200db',
      'a\u202eb',
      'a\ufe0fb',
      'a b',
      'a\u00a0b',
    ]
    expect(new Set(noms.map(cheminLisible)).size).toBe(noms.length)
  })

  it('peut passer deux fois', () => {
    expect(cheminLisible(cheminLisible(`a${RLO}b`))).toBe('a<U+202E>b')
  })
})
