const ACTIF =
  'button:not(:disabled, [tabindex="-1"]), input:not(:disabled, [tabindex="-1"]), textarea, select, [tabindex="0"]'

export function garderLeFocus() {
  let dernierEtSesParents: HTMLElement[] = []
  let attente: ReturnType<typeof setTimeout> | undefined

  function retenir({ target }: FocusEvent) {
    dernierEtSesParents = []
    for (let e = target as HTMLElement | null; e; e = e.parentElement) dernierEtSesParents.push(e)
  }
  function perdu() {
    const [dernier] = dernierEtSesParents
    if (!dernier || document.activeElement !== document.body) return false
    return !dernier.isConnected || dernier.matches(':disabled')
  }
  function rendreAuVoisin() {
    attente = undefined
    if (!perdu()) return
    const [, ...parents] = dernierEtSesParents
    const abri = parents.find((e) => e.isConnected)
    const voisin = abri?.matches(ACTIF) ? abri : abri?.querySelector<HTMLElement>(ACTIF)
    dernierEtSesParents = []
    voisin?.focus({ preventScroll: true })
  }

  const veille = new MutationObserver(() => {
    if (attente === undefined && perdu()) attente = setTimeout(rendreAuVoisin)
  })
  veille.observe(document.body, { subtree: true, childList: true, attributeFilter: ['disabled'] })
  window.addEventListener('focusin', retenir)
  return () => {
    clearTimeout(attente)
    veille.disconnect()
    window.removeEventListener('focusin', retenir)
  }
}
