const PREFIXE = 'publicateur.'

export function lire<T>(cle: string, defaut: T): T {
  try {
    const texte = localStorage.getItem(PREFIXE + cle)
    return texte === null ? defaut : (JSON.parse(texte) as T)
  } catch {
    return defaut
  }
}

export function garder(cle: string, valeur: unknown): void {
  try {
    localStorage.setItem(PREFIXE + cle, JSON.stringify(valeur))
  } catch {}
}

export function limiter(vider: () => void, intervalle: number): () => void {
  let dernier = -Infinity
  let prevu = false
  return () => {
    if (prevu) return
    prevu = true
    const reste = Math.max(0, dernier + intervalle - performance.now())
    setTimeout(() => {
      prevu = false
      dernier = performance.now()
      vider()
    }, reste)
  }
}
