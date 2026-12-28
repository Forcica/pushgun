<script lang="ts">
  import { autour } from '../lib/autour'
  import { cheminLisible } from '../lib/lisible'
  import { mesureur, raccourcir } from '../lib/raccourcir'
  import { t, taille } from '../lib/textes'

  interface Props {
    chemin: string
    octets: number
    fichiers?: number | null
  }
  let { chemin, octets, fichiers = null }: Props = $props()

  const dossier = $derived(
    cheminLisible(chemin.slice(0, Math.max(0, chemin.lastIndexOf('/')))) || t('milieu.racine'),
  )
  const bouts = $derived(
    fichiers === null
      ? autour('milieu.detail', 'dossier', { taille: taille(octets) })
      : autour('milieu.detail_modele', 'dossier', { n: fichiers, taille: taille(octets) }),
  )
  let noeud = $state<HTMLElement>()
  let place = $state(0)
  const court = $derived.by(() => {
    if (!noeud || !place) return dossier
    const mesurer = mesureur(noeud)
    return raccourcir(dossier, place - mesurer(bouts[0]) - mesurer(bouts[1]) - 1, mesurer)
  })
</script>

<span bind:this={noeud} bind:clientWidth={place} class="doux petit coupe detail">
  {bouts[0]}<span data-nom>{court}</span>{bouts[1]}
</span>

<style>
  .detail {
    display: block;
  }
</style>
