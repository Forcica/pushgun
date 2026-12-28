import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import {
  dateComplete,
  dateRelative,
  dateSure,
  datesCoteACote,
  enGo,
  liste,
  nombre,
  pourcent,
  taille,
} from './formats'
import { langue } from './langue.svelte'

beforeAll(async () => {
  Object.assign(globalThis, { document: { documentElement: {} } })
  await langue.choisir('fr')
})
afterAll(() => langue.choisir('en'))

const net = (texte: string) => texte.replace(/[\u00a0\u202f]/g, ' ')

describe('tailles', () => {
  it.each([
    [0, '0 o'],
    [999, '999 o'],
    [1200, '1,2 Ko'],
    [999_600, '1 Mo'],
    [2_600_000, '2,6 Mo'],
    [120_000_000, '120 Mo'],
    [1_320_000_000, '1,32 Go'],
    [12_340_000_000, '12,3 Go'],
    [-5, '0 o'],
  ])('%i octets', (octets, attendu) => expect(net(taille(octets))).toBe(attendu))
  it('se comparent à la limite en Go', () => {
    expect(net(enGo(312_000_000))).toBe('0,31 Go')
    expect(net(enGo(900_000))).toBe('900 Ko')
  })
})

describe('nombres', () => {
  it('suivent la langue', async () => {
    expect(net(nombre(10_000))).toBe('10 000')
    expect(net(pourcent(0.999))).toBe('99 %')
    expect(liste(['a', 'b', 'c'])).toBe('a, b et c')
    await langue.choisir('en')
    expect(nombre(10_000)).toBe('10,000')
    expect(net(taille(1_320_000_000))).toBe('1.32 GB')
    expect(liste(['a', 'b', 'c'])).toBe('a, b, and c')
    await langue.choisir('fr')
  })
})

describe('dates', () => {
  const maintenant = new Date(2026, 11, 27, 15, 0).getTime()
  const il_y_a = (secondes: number) => net(dateRelative(maintenant / 1000 - secondes, maintenant))
  it('relatives', () => {
    expect(il_y_a(20)).toBe("à l'instant")
    expect(il_y_a(20 * 60)).toBe('il y a 20 min')
    expect(il_y_a(3 * 3600)).toBe('il y a 3 h')
    expect(il_y_a(26 * 3600)).toBe('hier')
    expect(il_y_a(15 * 86_400)).toBe('12 déc.')
    expect(il_y_a(400 * 86_400)).toBe('22 nov. 2025')
  })
  it('le même jour côte à côte : l’heure', () => {
    const a = (jour: number, heures: number, minutes: number) =>
      new Date(2026, 11, jour, heures, minutes).getTime() / 1000
    const deux = (x: number, y: number) => datesCoteACote(x, y, maintenant).map(net)
    expect(deux(a(26, 19, 31), a(26, 20, 28))).toEqual(['hier, 19:31', 'hier, 20:28'])
    expect(deux(a(27, 9, 5), a(27, 14, 59))).toEqual(['aujourd’hui, 09:05', 'aujourd’hui, 14:59'])
    expect(deux(a(12, 0, 0), a(12, 23, 59))).toEqual(['12 déc., 00:00', '12 déc., 23:59'])
    expect(deux(a(25, 23, 59), a(26, 0, 1))).toEqual(['25 déc.', 'hier'])
    expect(datesCoteACote(null, a(26, 0, 1), maintenant).map(net)).toEqual([
      'date inconnue',
      'hier',
    ])
  })
  it('impossibles', () => {
    for (const fausse of [0, null, undefined, -1, 9e14, 1.7e12, Number.NaN, 4_102_444_800]) {
      expect(dateSure(fausse)).toBeNull()
      expect(dateRelative(fausse, maintenant)).toBe('date inconnue')
      expect(dateComplete(fausse)).toBeNull()
    }
  })
  it('un peu dans le futur : l’horloge du PC retarde', () =>
    expect(il_y_a(-600)).toBe("à l'instant"))
})
