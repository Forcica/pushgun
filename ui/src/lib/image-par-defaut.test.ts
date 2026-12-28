import { describe, expect, it } from 'vitest'
import { disposer, PLUS_PETIT, type Mesurer } from './image-par-defaut'

const mesurer: Mesurer = (texte) =>
  [...texte].reduce((l, x) => l + (x === ' ' ? 0.25 : x > '\u2e80' ? 1 : 0.62), 0)
const lignes = (titre: string) => disposer(titre, mesurer)?.lignes
const sansEspace = (texte: string) => texte.replace(/\s/g, '')

const TITRES = {
  court: 'Armes',
  numerote: 'Pack-9-VieuxPort',
  phrase: 'Contenu du serveur : armes, véhicules et tenues',
  'très long':
    'Modèles de personnages, armes blanches, véhicules de police, textures de la ville basse et sons des saisons, 2',
  'un mot de 40 lettres': 'Donaudampfschifffahrtsgesellschaftskapit',
  'un mot de fichier': 'rp_vieux_port_v2_textures_communes',
  chinois: '武器和车辆纹理合集第二部分',
  japonais: '古い港の武器と乗り物のテクスチャ集・パート2',
  coreen: '무기와 차량 텍스처 모음',
  arabe: 'أسلحة ومركبات الميناء القديم',
  cyrillique: 'Достопримечательности и транспорт старого порта',
  emoji: '🔥⚔️ Armes 🔥',
  famille: '👨‍👩‍👧‍👦'.repeat(6),
}

describe('le titre dans l’image', () => {
  for (const [quoi, titre] of Object.entries(TITRES))
    it(`${quoi} : entier, lisible, dans la flèche`, () => {
      const pose = disposer(titre, mesurer)!
      expect(pose.taille).toBeGreaterThanOrEqual(PLUS_PETIT)
      expect(sansEspace(pose.lignes.join(''))).toBe(sansEspace(titre))
      expect(pose.lignes.length * pose.taille).toBeLessThanOrEqual(292)
      for (const ligne of pose.lignes)
        expect(mesurer(ligne) * pose.taille).toBeLessThanOrEqual(450 - 38 - 26)
    })

  it('vide : la flèche seule', () => {
    for (const titre of ['', '   ', '\n', '\u200b\u202e'])
      expect(disposer(titre, mesurer)).toBeNull()
  })
  it('plus long que la place : il finit par des points', () => {
    const pose = disposer('W'.repeat(400), mesurer)!
    expect(pose.taille).toBe(PLUS_PETIT)
    expect(pose.lignes.at(-1)).toMatch(/W…$/)
  })
  it('se coupe entre les mots, puis après « _ » ou devant une majuscule', () => {
    expect(lignes('Armes et véhicules')).toEqual(['Armes et', 'véhicules'])
    for (const ligne of lignes('rp_vieux_port_v2_textures')!.slice(0, -1))
      expect(ligne).toMatch(/_$/)
    expect(lignes('TexturesDesPersonnages')!.every((x) => /^\p{Lu}/u.test(x))).toBe(true)
  })
  it('la ponctuation reste avec son mot', () => {
    for (const ligne of lignes('Été « ça » (v2) [HD] : tout ce qu’il faut !')!) {
      expect(ligne).not.toMatch(/^[»)\]:!]/)
      expect(ligne).not.toMatch(/[«([]$/)
    }
  })
  it('un emoji composé ne se coupe pas', () => {
    for (const ligne of lignes(TITRES.famille)!) expect(ligne).toMatch(/^(👨‍👩‍👧‍👦)+$/u)
  })
  it('de droite à gauche, quand le titre commence ainsi', () => {
    expect(disposer(TITRES.arabe, mesurer)!.inverse).toBe(true)
    expect(disposer('2 حزمة', mesurer)!.inverse).toBe(true)
    expect(disposer('Pack حزمة', mesurer)!.inverse).toBe(false)
  })
})
