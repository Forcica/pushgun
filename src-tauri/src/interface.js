(() => {
  const DU_NAVIGATEUR = new Set(['g', 'j', 'o', 'p', 'r', 's', 'u'])
  window.addEventListener(
    'keydown',
    (e) => {
      const lettre = e.ctrlKey && !e.altKey && DU_NAVIGATEUR.has(e.key.toLowerCase())
      if (lettre || e.key === 'F3' || e.key === 'F7') e.preventDefault()
    },
    true,
  )
  const attendre = () => {
    const cible = document.getElementById('app')
    if (!cible) return
    const prete = () => {
      if (!cible.childElementCount) return false
      window.__TAURI_INTERNALS__.invoke('interface_prete')
      return true
    }
    if (prete()) return
    const veille = new MutationObserver(() => prete() && veille.disconnect())
    veille.observe(cible, { childList: true })
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', attendre)
  else attendre()
})()
