import { IntlMessageFormat } from 'intl-messageformat'
import ecran from '../../../langues/en/interface.json'
import moteur from '../../../langues/en/moteur.json'
import { lisible } from './lisible'

type Arbre = { [cle: string]: string | Arbre }
type Feuilles<T, Avant extends string = ''> = {
  [K in keyof T & string]: T[K] extends string ? `${Avant}${K}` : Feuilles<T[K], `${Avant}${K}.`>
}[keyof T & string]

export type Cle = Feuilles<typeof ecran> | Feuilles<typeof moteur>
export type Valeurs = Record<string, string | number>

const SECOURS = 'en'
const FICHIERS = import.meta.glob<Arbre>(
  ['../../../langues/*/interface.json', '../../../langues/*/moteur.json'],
  { import: 'default' },
)
const codeDe = (chemin: string) => /langues\/([^/]+)\//.exec(chemin)![1]!
export const LANGUES = [...new Set(Object.keys(FICHIERS).map(codeDe))].sort()

export function aplatir(arbre: Arbre, avant = '', table = new Map<string, string>()) {
  for (const [cle, valeur] of Object.entries(arbre))
    if (typeof valeur === 'string') table.set(avant + cle, valeur)
    else aplatir(valeur, `${avant}${cle}.`, table)
  return table
}

export function nomDeLangue(code: string): string {
  const nom = new Intl.DisplayNames([code], { type: 'language' }).of(code) ?? code
  return nom.charAt(0).toLocaleUpperCase(code) + nom.slice(1)
}

const lisibles = (valeurs: Valeurs = {}) =>
  Object.fromEntries(
    Object.entries(valeurs).map(([nom, v]) => [nom, typeof v === 'string' ? lisible(v) : v]),
  )

class Langue {
  code = $state(SECOURS)
  private secours = aplatir(moteur, '', aplatir(ecran))
  private phrases = $state.raw(this.secours)
  private prets = new Map<string, IntlMessageFormat>()
  essai: {
    transformer?: (texte: string, cle: string) => string
  } = {}

  private async charger(code: string): Promise<Map<string, string>> {
    const chemins = Object.keys(FICHIERS).filter((chemin) => codeDe(chemin) === code)
    const arbres = await Promise.all(chemins.map((chemin) => FICHIERS[chemin]!()))
    const table = new Map<string, string>()
    for (const arbre of arbres) aplatir(arbre, '', table)
    return table
  }

  async choisir(voulue: string) {
    const code = LANGUES.includes(voulue) ? voulue : SECOURS
    const phrases = await this.charger(code)
    this.prets.clear()
    this.phrases = phrases
    this.code = code
    document.documentElement.lang = code
  }

  dire(cle: string, valeurs?: Valeurs): string | null {
    const { code, phrases } = this
    let prete = this.prets.get(cle)
    if (!prete) {
      const phrase = phrases.get(cle)
      const secours = this.secours.get(cle)
      if (phrase === undefined && secours === undefined) return null
      prete = new IntlMessageFormat(phrase ?? secours!, phrase === undefined ? SECOURS : code)
      this.prets.set(cle, prete)
    }
    const texte = String(prete.format(lisibles(valeurs)))
    return this.essai.transformer?.(texte, cle) ?? texte
  }
}

export const langue = new Langue()

export function t(cle: Cle, valeurs?: Valeurs): string {
  return langue.dire(cle, valeurs) ?? cle
}
