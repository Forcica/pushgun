import { existsSync, readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const contrat = new URL('../../../docs/CONTRAT.md', import.meta.url)
const source = readFileSync(new URL('./moteur-tauri.ts', import.meta.url), 'utf8')

describe.skipIf(!existsSync(contrat))('branchement', () => {
  it('appelle exactement les commandes du contrat, avec leurs arguments', () => {
    const texte = readFileSync(contrat, 'utf8')
    const section = texte.slice(
      texte.indexOf('## Commandes Tauri'),
      texte.indexOf('## Comportements'),
    )
    const debut = texte.indexOf('## Assistant')
    const assistant =
      debut < 0
        ? ''
        : texte.slice(debut, texte.indexOf('### Événement', debut)).split('```').at(-1)!
    const mises = texte.slice(texte.indexOf('## Mises à jour'))
    const attendues = [
      ...(section + assistant + mises.split('```').at(-1)!.split('\nÉvénement')[0]!).matchAll(
        /`([a-z_]+)\(([^)`]*)\)[^`]*`/g,
      ),
    ].map(([, nom, liste = '']) =>
      `${nom} ${liste
        .replace(/\{[^}]*\}(\[\])?/g, '')
        .split(',')
        .map((a) => a.split(/[|:]/)[0]!.trim())
        .filter(Boolean)
        .join(' ')}`.trim(),
    )
    expect(attendues.length).toBeGreaterThan(30)
    const appels = [...source.matchAll(/appeler\('([a-z_]+)'(?:, \{ ([^}]*) \})?\)/g)].map(
      ([, nom, liste = '']) => `${nom} ${liste.split(', ').join(' ')}`.trim(),
    )
    const connus = appels.filter((a) => assistant || !/^\w+_assistant\b/.test(a))
    expect(connus.toSorted()).toEqual(attendues.toSorted())
  })
  it('écoute tous les événements', () => {
    const noms = [...source.matchAll(/ecouter\('(\w+)'/g)].map((m) => m[1])
    expect(noms).toEqual([
      'steam',
      'content',
      'image',
      'tache',
      'taches',
      'assistant',
      'mise_a_jour',
      'avancement_dossiers',
      'montrer_envois',
    ])
  })
})
