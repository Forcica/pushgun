import { expect, test } from './base.ts'
import { ecran, type LangueDEssai } from './outils.ts'
import { PRINCIPALES, RARES } from './vues.ts'

test.use({ viewport: { width: 1000, height: 640 } })

interface Defaut {
  quoi: string
  texte: string
}

function relever(fausse: boolean): Defaut[] {
  const defauts: Defaut[] = []
  const noter = (quoi: string, texte: string) =>
    defauts.push({ quoi, texte: texte.replace(/\s+/g, ' ').trim().slice(0, 90) })
  const boite = document.querySelector('dialog[open], :popover-open')
  const racine = boite ?? document.body

  const dIntl = /^(il y a |dans |hier|avant-hier|demain|\d{1,2} \p{L}+\.? \d{4})/u
  const enDur = (texte: string) => {
    const reste = texte
      .replace(/⟦[^⟧]*(⟧|$)|^[^⟦]*⟧/g, '')
      .replace(/ et /g, ' ')
      .trim()
    return /\p{L}{2,}/u.test(reste) && !dIntl.test(reste)
  }
  const cede = (e: Element, axe: 'overflowX' | 'overflowY') =>
    ['auto', 'scroll'].includes(getComputedStyle(e)[axe])
  const tailleEcrite = (e: Element, texte: string) => {
    const pinceau = document.createElement('canvas').getContext('2d')!
    pinceau.font = getComputedStyle(e).font
    return pinceau.measureText(texte).width
  }
  const place = (e: HTMLElement) => {
    const s = getComputedStyle(e)
    return e.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight)
  }

  const boites: { rect: DOMRect; noeud: Element; texte: string }[] = []
  const marche = document.createTreeWalker(racine, NodeFilter.SHOW_TEXT)
  while (marche.nextNode()) {
    const texte = marche.currentNode.textContent!.trim()
    const parent = marche.currentNode.parentElement!
    if (!texte || !parent.checkVisibility({ opacityProperty: true })) continue
    if (parent.closest('option, script, style, textarea, .infobulle, .fait')) continue
    const estUnNom = parent.closest('[data-nom]') !== null
    const finitParDesPoints = fausse && parent.closest('.detail') !== null
    if (fausse && !estUnNom && enDur(texte)) noter('en dur', texte)

    const plage = document.createRange()
    plage.selectNodeContents(marche.currentNode)
    const rects = [...plage.getClientRects()].filter((r) => r.width > 1)
    let visible = true
    for (let e: Element | null = parent; e && e !== racine.parentElement; e = e.parentElement) {
      const s = getComputedStyle(e)
      if (s.overflowX === 'visible' && s.overflowY === 'visible') continue
      const cadre = e.getBoundingClientRect()
      for (const r of rects) {
        const cote = r.left < cadre.left - 1.5 || r.right > cadre.right + 1.5
        const haut = r.top < cadre.top - 1.5 || r.bottom > cadre.bottom + 1.5
        if (haut && (cede(e, 'overflowY') || estUnNom)) visible = false
        if (haut && !cede(e, 'overflowY') && visible && !estUnNom) noter('coupé en hauteur', texte)
        if (cote && !cede(e, 'overflowX') && !estUnNom && !finitParDesPoints) noter('coupé', texte)
      }
    }
    if (!visible || parent.closest('.code')) continue
    for (const rect of rects) {
      boites.push({ rect, noeud: parent, texte })
      if (estUnNom || finitParDesPoints) continue
      for (const x of [rect.left + 2, rect.right - 2]) {
        const dessus = document.elementFromPoint(x, (rect.top + rect.bottom) / 2)
        if (!dessus || !(dessus.contains(parent) || parent.contains(dessus))) noter('caché', texte)
      }
    }
  }

  for (const [i, a] of boites.entries())
    for (const b of boites.slice(i + 1)) {
      if (a.noeud === b.noeud || a.noeud.contains(b.noeud) || b.noeud.contains(a.noeud)) continue
      if (a.noeud.closest('.coupe') || b.noeud.closest('.coupe')) continue
      const largeur = Math.min(a.rect.right, b.rect.right) - Math.max(a.rect.left, b.rect.left)
      const hauteur = Math.min(a.rect.bottom, b.rect.bottom) - Math.max(a.rect.top, b.rect.top)
      if (largeur > 1 && hauteur > 4) noter('se chevauchent', `${a.texte} / ${b.texte}`)
    }

  for (const e of racine.querySelectorAll<HTMLElement>('.bouton')) {
    const mots = (e.textContent ?? '').trim().split(/\s+/)
    const long = mots.reduce((a, b) => (tailleEcrite(e, b) > tailleEcrite(e, a) ? b : a))
    if (tailleEcrite(e, long) > place(e) + 1) noter('mot coupé', long)
  }

  for (const e of racine.querySelectorAll<HTMLElement>('input, textarea, select')) {
    const ecrit =
      e instanceof HTMLSelectElement
        ? (e.selectedOptions[0]?.textContent?.trim() ?? '')
        : (e.getAttribute('placeholder') ?? '')
    if (fausse && getComputedStyle(e).textOverflow === 'ellipsis') continue
    if (ecrit && !(e instanceof HTMLTextAreaElement) && tailleEcrite(e, ecrit) > place(e) + 1)
      noter('champ trop court', ecrit)
  }
  const noms = new Set(
    [...document.querySelectorAll('[data-nom]')].map((e) => e.textContent?.trim()),
  )
  if (fausse)
    for (const attribut of ['aria-label', 'aria-description', 'placeholder', 'title', 'alt'])
      for (const e of racine.querySelectorAll(`[${attribut}]`)) {
        const texte = e.getAttribute(attribut)!
        if (enDur(texte) && !noms.has(texte) && !e.closest('[data-nom]'))
          noter(`${attribut} en dur`, texte)
      }
  return defauts
}

for (const langue of ['longue', 'fr', 'en'] as LangueDEssai[])
  test.describe(`langue ${langue}`, () => {
    for (const { nom, scene, faire } of [...PRINCIPALES, ...RARES])
      test(nom, async ({ page }) => {
        const erreurs: string[] = []
        page.on('pageerror', (e) => erreurs.push(e.message))
        page.on('console', (m) => m.type() === 'error' && erreurs.push(m.text()))
        const e = ecran(page, langue)
        await e.ouvrir(scene)
        await faire?.(e)
        await page.mouse.move(620, 14)
        await page.waitForTimeout(250)
        expect(await page.evaluate(relever, langue === 'longue')).toEqual([])
        expect(erreurs).toEqual([])
      })
  })
