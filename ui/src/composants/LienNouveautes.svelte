<script lang="ts">
  import { app } from '../lib/application.svelte'
  import { t } from '../lib/textes'

  const nouveautes = $derived(app.miseAJour.nouveautes)
</script>

{#if nouveautes}
  <button
    type="button"
    class="lien"
    onclick={() => (app.boite = { nom: 'nouveautes', ...nouveautes })}
  >
    {t('maj.nouveautes')}
  </button>
{/if}
