import type { Attachment } from 'svelte/attachments'
import { lisible } from './lisible'

const DELAI = 600
let bulle: HTMLDivElement | null = null
let attente: ReturnType<typeof setTimeout> | undefined
let survole: Element | null = null
let aReprendre: Element | null = null

function montrerInfobulle(cible: Element, texte: string) {
  bulle ??= Object.assign(document.createElement('div'), { className: 'infobulle' })
  const hote = cible.closest('dialog, [popover]') ?? document.body
  if (bulle.parentElement !== hote) hote.append(bulle)
  bulle.setAttribute('role', 'tooltip')
  bulle.textContent = lisible(texte)
  bulle.hidden = false
  const place = cible.getBoundingClientRect()
  const { width, height } = bulle.getBoundingClientRect()
  const gauche = Math.min(
    Math.max(8, place.left + place.width / 2 - width / 2),
    innerWidth - width - 8,
  )
  const dessous = place.bottom + 8 + height < innerHeight
  bulle.style.left = `${Math.round(gauche)}px`
  bulle.style.top = `${Math.round(dessous ? place.bottom + 8 : place.top - height - 8)}px`
}

export function cacherInfobulle() {
  clearTimeout(attente)
  survole = null
  if (bulle) bulle.hidden = true
}

export function infobulle(texte: string | null | undefined, auFocus = true): Attachment {
  return (noeud) => {
    if (!texte) return
    const survol = () => {
      clearTimeout(attente)
      survole = noeud
      attente = setTimeout(() => montrerInfobulle(noeud, texte), DELAI)
    }
    if (aReprendre === noeud) {
      aReprendre = null
      if (noeud.matches(':hover')) survol()
    }
    const focus = () => {
      if (!auFocus || !noeud.matches(':focus-visible')) return
      montrerInfobulle(noeud, texte)
      survole = noeud
    }
    noeud.addEventListener('pointerenter', survol)
    noeud.addEventListener('pointerleave', cacherInfobulle)
    noeud.addEventListener('pointerdown', cacherInfobulle)
    noeud.addEventListener('focus', focus)
    noeud.addEventListener('blur', cacherInfobulle)
    return () => {
      if (survole === noeud) {
        cacherInfobulle()
        aReprendre = noeud
      }
      noeud.removeEventListener('pointerenter', survol)
      noeud.removeEventListener('pointerleave', cacherInfobulle)
      noeud.removeEventListener('pointerdown', cacherInfobulle)
      noeud.removeEventListener('focus', focus)
      noeud.removeEventListener('blur', cacherInfobulle)
    }
  }
}

export function bulleSiCoupe(texte: string, partie?: string): Attachment {
  return (noeud) => {
    const survol = () => {
      clearTimeout(attente)
      const coupe = (partie && noeud.querySelector(partie)) || noeud
      if (coupe.scrollWidth <= coupe.clientWidth && coupe.scrollHeight <= coupe.clientHeight + 1)
        return
      survole = noeud
      attente = setTimeout(() => montrerInfobulle(noeud, texte), DELAI)
    }
    noeud.addEventListener('pointerenter', survol)
    noeud.addEventListener('pointerleave', cacherInfobulle)
    return () => {
      if (survole === noeud) cacherInfobulle()
      noeud.removeEventListener('pointerenter', survol)
      noeud.removeEventListener('pointerleave', cacherInfobulle)
    }
  }
}
