<script lang="ts">
  import { app } from '../../lib/application.svelte'
  import type { RechercheDeDoublons } from '../../lib/recherche.svelte'
  import { t } from '../../lib/textes'

  let { recherche }: { recherche: RechercheDeDoublons } = $props()
</script>

<form
  onsubmit={(e) => {
    e.preventDefault()
    if (app.steam.connecte) void recherche.donner()
  }}
>
  <p>{t('doublons.intro')}</p>
  <label class="etiquette">
    {t('doublons.lien')}
    <input
      class="champ"
      spellcheck="false"
      autocomplete="off"
      placeholder={t('doublons.colle')}
      disabled={recherche.occupe !== null}
      bind:value={() => recherche.lien, (lien) => recherche.ecrire(lien)}
    />
  </label>
  {#if recherche.proposee}
    <p class="doux petit">{t('doublons.derniere', { titre: recherche.proposee.titre })}</p>
  {/if}
</form>

<style>
  form {
    flex: 1;
    min-height: 0;
  }
  form {
    display: grid;
    gap: 16px;
    align-content: start;
    padding: 14px 20px;
    overflow: auto;
  }
  form > p {
    padding-inline: 4px;
  }
</style>
