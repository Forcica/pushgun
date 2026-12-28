export interface LigneComparee {
  signe: ' ' | '+' | '-'
  texte: string
  numero: number | null
}

const CASES_MAX = 4_000_000

export function comparerTextes(avant: string, apres: string): LigneComparee[] {
  const a = avant.split(/\r?\n/)
  const b = apres.split(/\r?\n/)
  let debut = 0
  while (debut < a.length && debut < b.length && a[debut] === b[debut]) debut++
  let fin = 0
  while (
    fin < a.length - debut &&
    fin < b.length - debut &&
    a[a.length - 1 - fin] === b[b.length - 1 - fin]
  )
    fin++

  const lignes: LigneComparee[] = []
  let numero = 0
  const garder = (texte: string) => lignes.push({ signe: ' ', texte, numero: ++numero })
  const ajouter = (texte: string) => lignes.push({ signe: '+', texte, numero: ++numero })
  const retirer = (texte: string) => lignes.push({ signe: '-', texte, numero: null })

  b.slice(0, debut).forEach(garder)
  const retires = a.slice(debut, a.length - fin)
  const ajoutes = b.slice(debut, b.length - fin)
  const n = retires.length
  const m = ajoutes.length
  if (n * m > CASES_MAX) {
    retires.forEach(retirer)
    ajoutes.forEach(ajouter)
  } else {
    const longueurs = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1))
    for (let i = n - 1; i >= 0; i--)
      for (let j = m - 1; j >= 0; j--)
        longueurs[i]![j] =
          retires[i] === ajoutes[j]
            ? longueurs[i + 1]![j + 1]! + 1
            : Math.max(longueurs[i + 1]![j]!, longueurs[i]![j + 1]!)
    let i = 0
    let j = 0
    while (i < n || j < m) {
      if (i < n && j < m && retires[i] === ajoutes[j]) {
        garder(ajoutes[j]!)
        i++
        j++
      } else if (i < n && (j === m || longueurs[i + 1]![j]! >= longueurs[i]![j + 1]!))
        retirer(retires[i++]!)
      else ajouter(ajoutes[j++]!)
    }
  }
  b.slice(b.length - fin).forEach(garder)
  return lignes
}

export const toutEn = (texte: string, signe: '+' | '-' | ' '): LigneComparee[] =>
  texte
    .split(/\r?\n/)
    .map((ligne, i) => ({ signe, texte: ligne, numero: signe === '-' ? null : i + 1 }))
