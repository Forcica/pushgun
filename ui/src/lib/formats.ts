import { langue, t } from './langue.svelte'

const gardes = new Map<string, unknown>()
function garder<T>(cle: string, creer: (code: string) => T): T {
  const complete = `${langue.code} ${cle}`
  if (!gardes.has(complete)) gardes.set(complete, creer(langue.code))
  return gardes.get(complete) as T
}

// ─── Nombres et tailles ──────────────────────────────────────────────────────────────────────────

export function nombre(n: number, decimales = 0): string {
  return garder(
    `nombre ${decimales}`,
    (code) => new Intl.NumberFormat(code, { maximumFractionDigits: decimales }),
  ).format(n)
}

export function pourcent(part: number): string {
  return garder('pourcent', (code) => new Intl.NumberFormat(code, { style: 'percent' })).format(
    Math.floor(part * 100) / 100,
  )
}

const UNITES = ['octets.o', 'octets.ko', 'octets.mo', 'octets.go'] as const

function decimales(valeur: number, rang: number): number {
  if (rang === 0 || (rang === 1 && valeur >= 10)) return 0
  if (rang === 3) return valeur < 10 ? 2 : 1
  return valeur < 100 ? 1 : 0
}

export function taille(octets: number): string {
  let valeur = Math.max(0, octets)
  let rang = 0
  while (rang < 3 && valeur >= 999.5) {
    valeur /= 1000
    rang++
  }
  return t(UNITES[rang]!, { n: nombre(valeur, decimales(valeur, rang)) })
}

export function enGo(octets: number): string {
  return octets < 10_000_000 ? taille(octets) : t('octets.go', { n: nombre(octets / 1e9, 2) })
}

export function liste(elements: string[]): string {
  return garder(
    'liste',
    (code) => new Intl.ListFormat(code, { style: 'long', type: 'conjunction' }),
  ).format(elements)
}

// ─── Dates ───────────────────────────────────────────────────────────────────────────────────────

type DateRecue = number | null | undefined

const PREMIERE_DATE = Date.UTC(1990, 0, 1) / 1000
const UN_JOUR = 86_400

export function dateSure(secondes: DateRecue, maintenant = Date.now()): number | null {
  if (typeof secondes !== 'number') return null
  return secondes >= PREMIERE_DATE && secondes <= maintenant / 1000 + UN_JOUR ? secondes : null
}

const jourAvant = (date: Date, jours: number) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() - jours).toDateString()

const jourRelatif = (jours: number) =>
  garder('jour relatif', (code) => new Intl.RelativeTimeFormat(code, { numeric: 'auto' })).format(
    jours,
    'day',
  )

export const dateRelative = (recue: DateRecue, maintenant: number, avecAnnee = false): string =>
  dater(recue, maintenant, avecAnnee, (jour) => jour)

export const quand = (recue: DateRecue, maintenant: number): string =>
  dater(recue, maintenant, false, (jour) => t('temps.le', { date: jour }))

function dater(
  recue: DateRecue,
  maintenant: number,
  avecAnnee: boolean,
  ecrireLeJour: (jour: string) => string,
): string {
  const secondes = dateSure(recue, maintenant)
  if (secondes === null) return t('temps.inconnu')
  const ecart = maintenant / 1000 - secondes
  if (ecart < 60) return t('temps.instant')
  const relative = garder(
    'relative',
    (code) =>
      new Intl.RelativeTimeFormat(code, {
        numeric: 'auto',
        style: code === 'fr' ? 'short' : 'long',
      }),
  )
  if (ecart < 3600) return relative.format(-Math.floor(ecart / 60), 'minute')
  if (ecart < 12 * 3600) return relative.format(-Math.floor(ecart / 3600), 'hour')
  const date = new Date(secondes * 1000)
  const present = new Date(maintenant)
  if (date.toDateString() === present.toDateString()) return relative.format(0, 'day')
  if (date.toDateString() === jourAvant(present, 1)) return relative.format(-1, 'day')
  const annee = avecAnnee || date.getFullYear() !== present.getFullYear()
  const jour = garder(
    `jour ${annee}`,
    (code) =>
      new Intl.DateTimeFormat(code, {
        day: 'numeric',
        month: 'short',
        year: annee ? 'numeric' : undefined,
      }),
  ).format(date)
  return ecrireLeJour(jour)
}

export function datesCoteACote(a: DateRecue, b: DateRecue, maintenant: number): [string, string] {
  const [premiere, seconde] = [dateSure(a, maintenant), dateSure(b, maintenant)]
  const jour = (secondes: number) => new Date(secondes * 1000).toDateString()
  if (premiere === null || seconde === null || jour(premiere) !== jour(seconde))
    return [dateRelative(a, maintenant), dateRelative(b, maintenant)]
  const ecrire = (secondes: number) => {
    const ecart = Math.round(
      (new Date(new Date(maintenant).toDateString()).getTime() -
        new Date(jour(secondes)).getTime()) /
        (UN_JOUR * 1000),
    )
    const quand =
      ecart === 0 || ecart === 1 ? jourRelatif(-ecart) : dateRelative(secondes, maintenant)
    return t('temps.jour_et_heure', { jour: quand, heure: heure(secondes * 1000) })
  }
  return [ecrire(premiere), ecrire(seconde)]
}

export function dateComplete(recue: DateRecue): string | null {
  const secondes = dateSure(recue)
  if (secondes === null) return null
  return garder(
    'complete',
    (code) => new Intl.DateTimeFormat(code, { dateStyle: 'long', timeStyle: 'short' }),
  ).format(new Date(secondes * 1000))
}

export const heure = (ms: number) =>
  garder(
    'heure',
    (code) => new Intl.DateTimeFormat(code, { hour: '2-digit', minute: '2-digit' }),
  ).format(ms)
