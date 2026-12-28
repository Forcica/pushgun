<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import { app } from '../lib/application.svelte'
  import { lisible } from '../lib/lisible'
  import type { Nouveautes } from '../lib/mise-a-jour.svelte'
  import { t } from '../lib/textes'
  import Boite from './Boite.svelte'

  let { version, notes }: Nouveautes = $props()

  const maj = $derived(app.miseAJour)
  const aInstaller = $derived(maj.trouvee === version && !maj.avance)
  const fermer = () => (app.boite = null)
  function installer() {
    fermer()
    void maj.installer()
  }
</script>

<Boite titre={t('maj.nouveautes_de', { outil: app.nom, version })}>
  <p class="copiable" data-nom>{lisible(notes).trim()}</p>
  {#snippet bas()}
    <Bouton plein={!aInstaller} onclick={fermer}>{t('commun.fermer')}</Bouton>
    {#if aInstaller}
      <Bouton plein onclick={installer}>{t('maj.installer')}</Bouton>
    {/if}
  {/snippet}
</Boite>

<style>
  p {
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
</style>
