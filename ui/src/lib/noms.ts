const NUMEROTE = /^((\p{L}+)[\s_.-]*\d+)[\s_.-]+(.*\p{L}.*)$/u

export interface ANommer {
  id: string
  complet: string
  ici: boolean
  autrement: string[]
}
export interface Nom {
  nom: string
  debut: string | null
}

const ordre = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: 'base',
})
export const comparerNoms = (a: string, b: string) =>
  ordre.compare(a, b) || (a < b ? -1 : a > b ? 1 : 0)

const cle = (nom: string) => nom.toLowerCase()

function memesNoms(noms: Map<string, Nom>): string[][] {
  const groupes = new Map<string, string[]>()
  for (const [id, { nom }] of noms) groupes.set(cle(nom), [...(groupes.get(cle(nom)) ?? []), id])
  return [...groupes.values()].filter((ids) => ids.length > 1)
}

function motCommun(dossiers: ANommer[]): string | null {
  const comptes = new Map<string, number>()
  for (const { complet } of dossiers) {
    const mot = NUMEROTE.exec(complet)?.[2]
    if (mot) comptes.set(cle(mot), (comptes.get(cle(mot)) ?? 0) + 1)
  }
  for (const [mot, n] of comptes) if (n > 1 && n * 2 > dossiers.length) return mot
  return null
}

export function nommer(liste: ANommer[]): Map<string, Nom> {
  const parId = new Map(liste.map((x) => [x.id, x]))
  const commun = motCommun(liste.filter((x) => x.ici))
  const noms = new Map(
    liste.map(({ id, complet }): [string, Nom] => {
      const [, debut, mot, reste] = NUMEROTE.exec(complet) ?? []
      return mot && cle(mot) === commun
        ? [id, { nom: reste!, debut: debut! }]
        : [id, { nom: complet, debut: null }]
    }),
  )
  for (const ids of memesNoms(noms))
    for (const id of ids) noms.set(id, { nom: parId.get(id)!.complet, debut: null })
  for (const ids of memesNoms(noms)) {
    const choix = ids.map((id) => parId.get(id)!.autrement)
    const rang = choix[0]!.findIndex((_, i) => {
      const valeurs = choix.map((x) => cle(x[i] ?? ''))
      return valeurs.every(Boolean) && new Set(valeurs).size === ids.length
    })
    for (const [i, id] of ids.entries()) {
      const { nom } = noms.get(id)!
      const suite = choix[i]!.at(rang)!
      noms.set(id, { nom: cle(suite) === cle(nom) ? nom : `${nom} (${suite})`, debut: null })
    }
  }
  return noms
}
