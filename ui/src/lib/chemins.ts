import { cheminLisible } from './lisible'

export const nomDuDossier = (chemin: string) =>
  chemin.split(/[\\/]/).filter(Boolean).at(-1) ?? chemin

export const dossierParent = (chemin: string) => chemin.split(/[\\/]/).filter(Boolean).at(-2) ?? ''

export function nomCourt(chemin: string): string {
  const lettres = [...cheminLisible(nomDuDossier(chemin))]
  if (lettres.length <= 44) return lettres.join('')
  return `${lettres.slice(0, 26).join('')}…${lettres.slice(-16).join('')}`
}

export function estDans(parent: string, chemin: string): boolean {
  const net = (texte: string) =>
    `${texte.replace(/[\\/]+/g, '/').replace(/\/$/, '')}/`.toLowerCase()
  return net(chemin).startsWith(net(parent))
}

export const memeDossier = (a: string, b: string): boolean => estDans(a, b) && estDans(b, a)

const INTERDITS = /[<>:"/\\|?*\p{Cc}]|^[ ._-]|[ ._-]$|^(?:con|prn|aux|nul|com.|lpt.)(?:\.|$)/iu

export const nomPourWindows = (titre: string): string | null =>
  titre && [...titre].length <= 80 && !INTERDITS.test(titre) ? titre : null

export function titrePermis(titre: string): string {
  const lettres = [...titre]
  while (new TextEncoder().encode(lettres.join('')).length > 128) lettres.pop()
  return lettres.join('')
}
