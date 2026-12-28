type Clic = MouseEvent & { currentTarget: HTMLElement }

export const quiDure = (faire: () => unknown) => async (evenement: MouseEvent) => {
  const bouton = (evenement as Clic).currentTarget
  if (bouton.hasAttribute('aria-busy')) return
  const suite = faire()
  if (!(suite instanceof Promise)) return
  bouton.setAttribute('aria-busy', 'true')
  await suite.catch(() => {})
  bouton.removeAttribute('aria-busy')
}
