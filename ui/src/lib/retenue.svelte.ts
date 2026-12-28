import { tick } from 'svelte'

const ATTENTE = 1000

let voulu = false
const retenus = new Set<() => void>()

export function choixVoulu() {
  voulu = true
  for (const lacher of retenus) lacher()
  void tick().then(() => (voulu = false))
}

export function retenir(prendUnePlace: boolean) {
  let eteint = $state(prendUnePlace && !voulu)
  $effect(() => {
    if (!eteint) return
    const lacher = () => (eteint = false)
    let minuteur: ReturnType<typeof setTimeout> | undefined
    const image = requestAnimationFrame(() => (minuteur = setTimeout(lacher, ATTENTE)))
    retenus.add(lacher)
    return () => {
      cancelAnimationFrame(image)
      clearTimeout(minuteur)
      retenus.delete(lacher)
    }
  })
  return {
    get eteint() {
      return eteint
    },
  }
}
