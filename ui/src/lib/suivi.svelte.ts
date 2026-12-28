import { untrack } from 'svelte'
import { app } from './application.svelte'
import { langue } from './langue.svelte'

export function suivreLeContent() {
  const c = $derived(app.contents.courant)
  const id = $derived(c && !c.lien ? c.id : null)
  const situation = $derived(c ? app.contents.situation(c.id) : null)
  const onglet = $derived(c ? app.contents.vue(c.id).onglet : null)
  const liee = $derived(id !== null && c!.dossier !== null)

  const signature = $derived(
    c &&
      [c.versionEnLigne, c.baseVersion, c.aPublier + c.decoches, c.aRecuperer, c.conflits].join() +
        [c.taille, c.date, app.verification.finies, langue.code].join(),
  )
  const lisible = $derived(
    liee && !['inconnu', 'dossier', 'erreur', 'encours', null].includes(situation),
  )
  const annonce = $derived(id && situation === 'choisir' ? app.contents.annonces.get(id) : 0)
  $effect(() => {
    void signature
    void annonce
    if (!id || !lisible) return
    untrack(() => app.lectures.relire(id).catch(() => {}))
  })
  $effect(() => {
    void signature
    if (!id || situation !== 'publier') return
    untrack(() => app.lectures.controler(id).catch(() => {}))
  })

  const comparable = $derived(liee && situation !== 'dossier')
  $effect(() => {
    void signature
    if (!id || !comparable) return
    untrack(() => app.doublons.de(id).lire())
  })

  const publiee = $derived(c?.versionEnLigne)
  const voitVersions = $derived(
    onglet === 'historique' || situation === 'telecharger' || situation === 'choisir',
  )
  $effect(() => {
    void publiee
    if (!id || !voitVersions) return
    untrack(() => app.lectures.lireVersions(id))
  })

  const sansListe = $derived.by(() => {
    void app.lectures.tour
    return situation === 'telecharger' && app.lectures.listes.get(c!.id)?.workshop === null
  })
  const voitPage = $derived(
    onglet === 'fiche' ||
      (onglet === 'changements' && situation !== 'encours' && (!lisible || sansListe)),
  )
  $effect(() => {
    void publiee
    if (!id || !voitPage || !app.steam.connecte) return
    untrack(() => app.lectures.lireFiche(id))
  })
}
