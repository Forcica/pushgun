import { readdirSync, readFileSync } from 'node:fs'
import { IntlMessageFormat } from 'intl-messageformat'
import { describe, expect, it } from 'vitest'
import { aplatir, langue, LANGUES } from './langue.svelte'

const racine = new URL('../../../langues/', import.meta.url)
const lire = (code: string) =>
  ['interface', 'moteur'].reduce(
    (table, fichier) =>
      aplatir(
        JSON.parse(readFileSync(new URL(`${code}/${fichier}.json`, racine), 'utf8')),
        '',
        table,
      ),
    new Map<string, string>(),
  )
const TABLES = new Map(LANGUES.map((code) => [code, lire(code)]))
const anglais = TABLES.get('en')!

interface Noeud {
  type: number
  value?: string
  options?: Record<string, { value: Noeud[] }>
}
const PLURIEL = 6
function parcourir(noeuds: Noeud[], voir: (n: Noeud) => void) {
  for (const n of noeuds) {
    voir(n)
    for (const option of Object.values(n.options ?? {})) parcourir(option.value, voir)
  }
}
function lirePhrase(phrase: string, code: string) {
  const variables = new Set<string>()
  const pluriels: string[][] = []
  parcourir(new IntlMessageFormat(phrase, code).getAst() as Noeud[], (n) => {
    if (n.type !== 0 && n.value) variables.add(n.value)
    if (n.type === PLURIEL) pluriels.push(Object.keys(n.options!))
  })
  return { variables: [...variables].sort(), pluriels }
}

describe.each(LANGUES)('langue %s', (code) => {
  const table = TABLES.get(code)!
  it('a les mêmes phrases que l’anglais', () => {
    expect([...table.keys()].sort()).toEqual([...anglais.keys()].sort())
  })
  it('a les mêmes variables que l’anglais', () => {
    const variables = (t: Map<string, string>, c: string) =>
      Object.fromEntries([...t].map(([cle, phrase]) => [cle, lirePhrase(phrase, c).variables]))
    expect(variables(table, code)).toEqual(variables(anglais, 'en'))
  })
  it('a toutes les formes de pluriel de sa langue', () => {
    const regles = new Intl.PluralRules(code)
    const formes = new Set(Array.from({ length: 201 }, (_, n) => regles.select(n)))
    for (const [cle, phrase] of table)
      for (const options of lirePhrase(phrase, code).pluriels)
        for (const forme of [...formes, 'other']) expect(options, cle).toContain(forme)
  })
  it('n’a ni phrase vide, ni espace au bord', () => {
    for (const [cle, phrase] of table) {
      expect(phrase, cle).not.toBe('')
      expect(phrase, cle).toBe(phrase.trim())
    }
  })
})

describe('pluriels', () => {
  const dire = (code: string, phrase: string) => (n: number) =>
    String(new IntlMessageFormat(phrase, code).format({ n }))
  it.each([1, 2, 5, 21, 22])('russes, avec %i', (n) => {
    const phrase = '{n, plural, one {# файл} few {# файла} many {# файлов} other {# файла}}'
    const attendu = { 1: '1 файл', 2: '2 файла', 5: '5 файлов', 21: '21 файл', 22: '22 файла' }
    expect(dire('ru', phrase)(n)).toBe(attendu[n as 1])
  })
  it.each([1, 2, 5, 21, 22])('polonais, avec %i', (n) => {
    const phrase = '{n, plural, one {# plik} few {# pliki} many {# plików} other {# pliku}}'
    const attendu = { 1: '1 plik', 2: '2 pliki', 5: '5 plików', 21: '21 plików', 22: '22 pliki' }
    expect(dire('pl', phrase)(n)).toBe(attendu[n as 1])
  })
})

// ─── Code ────────────────────────────────────────────────────────────────────────────────────────

const sources = (readdirSync(new URL('../', import.meta.url), { recursive: true }) as string[])
  .map((nom) => nom.replaceAll('\\', '/'))
  .filter((nom) => /\.(ts|svelte)$/.test(nom) && !/\.test\.ts$|^lib\/demo\//.test(nom))
  .map((nom) => ({ nom, texte: readFileSync(new URL(`../${nom}`, import.meta.url), 'utf8') }))

const sansCommentaire = (code: string) =>
  code.replace(/\/\*[\s\S]*?\*\/|<!--[\s\S]*?-->/g, '').replace(/^\s*\/\/.*$/gm, '')

function sansAccolades(texte: string): string {
  let reste = ''
  let profondeur = 0
  for (const lettre of texte) {
    if (lettre === '{') profondeur++
    else if (lettre === '}') profondeur--
    else if (profondeur === 0) reste += lettre
  }
  return reste
}

describe('les textes de l’écran', () => {
  it('servent tous', () => {
    const code = sources.map(({ texte }) => sansCommentaire(texte)).join('\n')
    const motifs = [
      ...code.matchAll(
        /(['"`])((?:[a-z]\w*\.)+(?:\w|\$\{(?:[^{}]|\{[^{}]*\})*\})+(?:\.(?:\w|\$\{[\w.]+\})+)?)\1/g,
      ),
    ]
      .map(([, , cle]) => cle!)
      .map(
        (cle) =>
          new RegExp(
            `^${cle.replaceAll('.', '\\.').replace(/\$\{(?:[^{}]|\{[^{}]*\})*\}/g, '\\w+')}$`,
          ),
      )
    const ecran = aplatir(JSON.parse(readFileSync(new URL('en/interface.json', racine), 'utf8')))
    expect([...ecran.keys()].filter((cle) => !motifs.some((m) => m.test(cle)))).toEqual([])
  })

  it('ne sont jamais écrits dans un composant', () => {
    const trouves: string[] = []
    for (const { nom, texte } of sources.filter((s) => s.nom.endsWith('.svelte'))) {
      const balises = sansAccolades(
        sansCommentaire(texte).replace(/<(script|style)[\s\S]*?<\/\1>/g, ''),
      )
      for (const [, attribut, valeur] of balises.matchAll(
        /\s(aria-label|aria-description|title|placeholder|alt|label)="([^"]*)"/g,
      ))
        if (/\p{L}/u.test(valeur!)) trouves.push(`${nom} ${attribut} ${valeur}`)
      const visible = balises.replace(/=>/g, '').replace(/<[^>]*>/g, ' ')
      for (const mot of visible.split(/\s+/)) if (/\p{L}/u.test(mot)) trouves.push(`${nom} ${mot}`)
    }
    expect(trouves).toEqual([])
  })

  it('ne sont jamais écrits dans le code', () => {
    const trouves: string[] = []
    for (const { nom, texte } of sources) {
      const code = sansCommentaire(texte)
        .replace(/<style[\s\S]*?<\/style>/g, '')
        .replace(/new Error\([^)]*\)/g, '')
        .replace(/generics="[^"]*"/g, '')
      for (const [, , chaine] of code.matchAll(/(['"`])((?:\\.|(?!\1)[^\\\n])*)\1/g))
        if (/^\p{Lu}[\p{L}'’]* \p{L}/u.test(chaine!) || /[àâçéèêëîïôûùœ]/i.test(chaine!))
          trouves.push(`${nom} ${chaine}`)
    }
    expect(trouves).toEqual([])
  })
})

describe('dire', () => {
  it('remplit la phrase, et rend null pour une clé inconnue', () => {
    expect(langue.dire('agir.publier', { n: 9 })).toBe(
      String(new IntlMessageFormat(anglais.get('agir.publier')!, 'en').format({ n: 9 })),
    )
    expect(langue.dire('erreur.jamais_vue.titre')).toBeNull()
  })
})
