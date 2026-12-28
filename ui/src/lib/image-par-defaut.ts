import { lisible } from './lisible'
import { policeDesTitresEcrit } from './titre'

const COTE = 512
const HAUT = 376
const CORPS = 262
const MARGE = 38
const AIR = 26
const HAUT_DU_TEXTE = HAUT - 84
export const PLUS_PETIT = 28

const ENCRE = '#0f1013'
const BLANC = '#ffffff'
const GRIS = '#8b8d94'

// ─── Titre ───────────────────────────────────────────────────────────────────────────────────────

export type Mesurer = (texte: string) => number
export interface Disposition {
  taille: number
  lignes: string[]
  inverse: boolean
}

const MOTS = new Intl.Segmenter(undefined, { granularity: 'word' })
const LETTRES = new Intl.Segmenter(undefined, { granularity: 'grapheme' })
const lettres = (texte: string) => [...LETTRES.segment(texte)].map((x) => x.segment)

const OUVRE = /^[\p{Ps}\p{Pi}]/u
const FERME = /^[\p{Pe}\p{Pf}!?:;%]/u
function mots(titre: string): string[] {
  const sorties: string[] = []
  let mot = ''
  let ecrit = false
  const finir = () => {
    if (mot) sorties.push(mot)
    mot = ''
    ecrit = false
  }
  for (const { segment, isWordLike } of MOTS.segment(titre)) {
    const ouvre = OUVRE.test(segment)
    if ((isWordLike && ecrit) || ouvre) finir()
    else if (!mot && FERME.test(segment)) mot = sorties.pop() ?? ''
    mot += segment
    ecrit ||= isWordLike === true
    if (segment === ' ' && !OUVRE.test(mot.trimEnd().at(-1) ?? '')) finir()
  }
  finir()
  return sorties
}
const morceaux = (mot: string) => mot.split(/(?<=_)(?=[^_])|(?<=\p{Ll})(?=\p{Lu})/u)

const bord = (y: number) => CORPS + HAUT / 2 - Math.abs(y - HAUT / 2)
function places(n: number, pas: number): number[] {
  const haut = (HAUT - n * pas) / 2
  return Array.from({ length: n }, (_, i) => {
    const y = haut + i * pas
    return Math.min(bord(y + pas * 0.1), bord(y + pas * 0.9)) - MARGE - AIR
  })
}

const INVERSE =
  /^[^\p{L}]*[\p{Script=Arabic}\p{Script=Hebrew}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}]/u

export function disposer(texte: string, mesurer: Mesurer, interligne = 1): Disposition | null {
  const titre = lisible(texte).replace(/\s+/gu, ' ').trim()
  if (!titre) return null
  const inverse = INVERSE.test(titre)
  const largeurs = new Map<string, number>()
  const large = (x: string) => {
    let largeur = largeurs.get(x)
    if (largeur === undefined) largeurs.set(x, (largeur = mesurer(x)))
    return largeur
  }

  function remplir(suite: string[], taille: number, n: number, casser: boolean): string[] | null {
    const place = places(n, taille * interligne)
    if (inverse) place.fill(Math.min(...place))
    const tient = (x: string, i: number) => large(x.trimEnd()) * taille <= place[i]!
    const lignes = ['']
    const poser = (morceau: string): boolean => {
      const i = lignes.length - 1
      if (tient(lignes[i]! + morceau, i)) lignes[i] += morceau
      else if (lignes[i] && i + 1 < n && tient(morceau, i + 1)) lignes.push(morceau)
      else return false
      return true
    }
    for (const mot of suite)
      if (!poser(mot) && !(casser && lettres(mot).every((lettre) => poser(lettre)))) return null
    return lignes.length === n ? lignes.map((x) => x.trim()) : null
  }
  function chercher(
    suite: string[],
    de: number,
    a: number,
    casser = false,
    fin = 3,
  ): Disposition | null {
    for (let taille = de; taille >= a; taille -= 2)
      for (let n = 1; n * taille * interligne <= HAUT_DU_TEXTE; n++) {
        const lignes = remplir(suite, taille, n, casser)
        const seules = n > 1 && lettres(lignes?.at(-1) ?? '').length < fin
        if (lignes && !seules) return { taille, lignes, inverse }
      }
    return null
  }

  const entiers = mots(titre)
  const coupes = entiers.flatMap(morceaux)
  const choix =
    chercher(entiers, 88, 40) ??
    chercher(coupes, 88, 40) ??
    chercher(entiers, 38, PLUS_PETIT) ??
    chercher(coupes, 38, PLUS_PETIT) ??
    chercher(coupes, 56, PLUS_PETIT, true) ??
    chercher(coupes, 56, PLUS_PETIT, true, 1)
  if (choix) return choix
  const toutes = lettres(titre)
  while (toutes.pop()) {
    const debut = `${toutes.join('').trimEnd()}…`
    const court = chercher(mots(debut), PLUS_PETIT, PLUS_PETIT, true, 1)
    if (court) return court
  }
  return null
}

// ─── Dessin ──────────────────────────────────────────────────────────────────────────────────────

function police(titre: string): string {
  const asie = ['"Microsoft YaHei UI"', '"Yu Gothic UI"', '"Malgun Gothic"']
  const premiere = /[\u3040-\u30ff]/.test(titre) ? 1 : /[\uac00-\ud7af]/.test(titre) ? 2 : 0
  asie.unshift(...asie.splice(premiere, 1))
  return `"Segoe UI", ${asie.join(', ')}, system-ui, sans-serif`
}

const SIGNE = 'M5 17.5H47L73.5 44L47 70.5H25V90.4H5ZM25 34V54H40L50 44L40 34Z'
const FLECHE = 'M57 17.5H71L97.5 44L71 70.5H57L83.5 44Z'
const NOM =
  'M39.6 101Q28.8 101 20.7 97.6Q12.5 94.3 8.1 87.1Q3.7 79.9 3.7 68.5V27.1H23.5V68.5Q23.5 73.3 25 76.9Q26.5 80.5 30 82.5Q33.5 84.5 39.6 84.5Q44.7 84.5 48.3 83Q51.9 81.6 53.8 78Q55.8 74.5 55.8 68.5V27.1H75.7V68.5Q75.7 78.4 71.9 85.8Q68.1 93.1 60.2 97Q52.2 101 39.6 101ZM115.6 101Q103.3 101 95.4 97.8Q87.4 94.7 83.5 89.2Q79.7 83.7 79.6 76.6H100.6Q100.7 79.8 102.5 82.2Q104.3 84.6 107.7 85.9Q111.2 87.2 116.4 87.2Q120.8 87.2 123.8 86.3Q126.8 85.4 128.4 83.7Q130 82 130 79.5Q130 77.3 129.1 75.9Q128.3 74.5 126.3 73.7Q124.4 72.9 121.3 72.4Q118.1 71.9 113.4 71.4Q105.3 70.4 99.3 68.8Q93.3 67.3 89.3 64.8Q85.4 62.3 83.4 58.5Q81.5 54.7 81.5 49.4Q81.5 41.9 85.5 36.8Q89.6 31.6 97.2 28.9Q104.8 26.2 115.3 26.2Q124.9 26.2 132 28.8Q139.2 31.3 143.3 36.3Q147.5 41.2 148.1 48.4H127.7Q127.4 45.3 125.7 43.4Q123.9 41.6 121.1 40.7Q118.3 39.8 114.5 39.8Q110.6 39.8 107.8 40.7Q105 41.5 103.6 43.2Q102.2 44.8 102.2 47Q102.2 49.7 103.6 51.1Q105 52.5 108.6 53.2Q112.2 54 118.8 54.7Q127.1 55.7 133.1 57.2Q139.2 58.6 143.1 61.2Q147 63.8 148.9 67.8Q150.8 71.9 150.8 77.9Q150.8 85.1 146.7 90.3Q142.6 95.5 134.8 98.2Q127 101 115.6 101ZM156.1 100V27.1H176.2V100ZM211.8 100V27.1H231.9V100ZM173.4 70.8V55.1H214.6V70.8ZM274.4 101Q266.2 101 259.4 98.4Q252.6 95.8 247.7 90.9Q242.8 86.1 240.2 79.4Q237.5 72.8 237.5 64.6Q237.5 55.5 240.5 48.4Q243.5 41.3 249 36.3Q254.6 31.4 262.5 28.8Q270.4 26.1 280.2 26.1Q290.9 26.1 299.3 29.3Q307.7 32.5 312.8 38.3Q318 44.1 318.8 51.9H298.3Q297.6 49 295.1 46.7Q292.7 44.4 288.9 43Q285.1 41.7 280.3 41.7Q272.7 41.7 267.7 44.6Q262.8 47.4 260.3 52.4Q257.9 57.4 257.9 64.1Q257.9 69.3 259.4 73.3Q260.9 77.3 263.7 80Q266.6 82.8 270.5 84.2Q274.5 85.6 279.3 85.6Q284.6 85.6 289.1 84Q293.5 82.3 296.2 79.3Q298.9 76.4 298.9 72.5V69.7L301.6 72.8H278.7V59.5H319.7V100H303.7L303 89.2H302.2Q300.2 92.9 296 95.5Q291.8 98.2 286.3 99.6Q280.8 101 274.4 101ZM361.6 101Q350.8 101 342.7 97.6Q334.5 94.3 330.1 87.1Q325.7 79.9 325.7 68.5V27.1H345.5V68.5Q345.5 73.3 347 76.9Q348.5 80.5 352 82.5Q355.5 84.5 361.6 84.5Q366.7 84.5 370.3 83Q373.9 81.6 375.8 78Q377.8 74.5 377.8 68.5V27.1H397.7V68.5Q397.7 78.4 393.9 85.8Q390.1 93.1 382.2 97Q374.2 101 361.6 101ZM405.5 100V27.1H429.9L462.2 73.8H462.9L462.4 52.5V27.1H482.4V100H458.3L426 53.9H425.2L425.8 74.4V100Z'

type Point = [x: number, y: number]
const CONTOUR: Point[] = [
  [0, 0],
  [CORPS, 0],
  [CORPS + HAUT / 2, HAUT / 2],
  [CORPS, HAUT],
  [0, HAUT],
]
const SUIVANTE: Point[] = [
  [CORPS + 46, 0],
  [CORPS + 108, 0],
  [CORPS + 108 + HAUT / 2, HAUT / 2],
  [CORPS + 108, HAUT],
  [CORPS + 46, HAUT],
  [CORPS + 46 + HAUT / 2, HAUT / 2],
]

function dessiner(titre: string, dansLaPolice: boolean): string {
  const toile = document.createElement('canvas')
  toile.width = toile.height = COTE
  const c = toile.getContext('2d')!
  const tracer = (points: Point[]) => {
    c.beginPath()
    for (const [x, y] of points) c.lineTo(x, y)
    c.closePath()
  }
  c.fillStyle = ENCRE
  c.fillRect(0, 0, COTE, COTE)
  tracer(SUIVANTE)
  c.fillStyle = GRIS
  c.fill()
  tracer(CONTOUR)
  c.fillStyle = BLANC
  c.fill()

  const ecrire = (taille: number) => {
    c.font = dansLaPolice ? `800 ${taille}px "Titres"` : `700 ${taille}px ${police(titre)}`
    c.fontStretch = dansLaPolice ? 'expanded' : 'normal'
    c.letterSpacing = dansLaPolice ? `${-0.035 * taille}px` : '0px'
  }
  ecrire(100)
  const interligne = dansLaPolice ? 1 : 1.2
  const pose = disposer(titre, (x) => c.measureText(x).width / 100, interligne)
  if (pose) {
    const { taille, lignes, inverse } = pose
    const pas = taille * interligne
    ecrire(taille)
    c.save()
    tracer(CONTOUR)
    c.clip()
    c.fillStyle = ENCRE
    c.direction = inverse ? 'rtl' : 'ltr'
    c.textAlign = inverse ? 'right' : 'left'
    const droite = Math.max(...lignes.map((x) => c.measureText(x).width))
    const x = MARGE + (inverse ? droite : -0.03 * taille)
    const haut = (HAUT - lignes.length * pas) / 2
    for (const [i, ligne] of lignes.entries())
      c.fillText(ligne, x, haut + (i + 0.5) * pas + 0.32 * taille)
    c.restore()
  }

  c.translate(MARGE - 5 * 0.66, 420 - 17.5 * 0.66)
  c.scale(0.66, 0.66)
  c.fillStyle = BLANC
  c.fill(new Path2D(SIGNE), 'evenodd')
  c.fillStyle = GRIS
  c.fill(new Path2D(FLECHE))
  c.fillStyle = BLANC
  c.translate(102, -9.6)
  c.fill(new Path2D(NOM))
  return toile.toDataURL('image/png')
}

let chargement: Promise<boolean> | null = null
const policeDesTitres = () =>
  (chargement ??= document.fonts.load('expanded 800 100px "Titres"').then(
    (polices) => polices.length > 0,
    () => false,
  ))

export async function imageParDefaut(titre: string): Promise<string> {
  const chargee = await policeDesTitres()
  return dessiner(titre, chargee && policeDesTitresEcrit(titre))
}
