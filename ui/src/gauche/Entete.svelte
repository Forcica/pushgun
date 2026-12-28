<script lang="ts">
  import Icone from '../composants/Icone.svelte'
  import { app } from '../lib/application.svelte'
  import { infobulle } from '../lib/infobulle'
  import { t } from '../lib/textes'
  import MenuAjouter from './MenuAjouter.svelte'

  let { champ = $bindable() }: { champ?: HTMLInputElement } = $props()
</script>

<div class="entete">
  {#if app.contents.lignes.length}
    <label class="cherche">
      <Icone nom="chercher" />
      <input
        bind:this={champ}
        bind:value={app.contents.recherche}
        placeholder={t('gauche.rechercher')}
        aria-label={t('gauche.rechercher_content')}
        spellcheck="false"
        onkeydown={(e) => {
          if (e.key !== 'Escape' || !app.contents.recherche) return
          app.contents.recherche = ''
          e.stopPropagation()
        }}
      />
    </label>
  {:else}
    <h2>{t('gauche.titre')}</h2>
  {/if}
  <MenuAjouter />
  <button
    type="button"
    class="icone"
    aria-label={t('gauche.verifier')}
    aria-busy={app.verification.enCours || undefined}
    disabled={app.premier}
    onclick={() => app.verification.lancer()}
    {@attach infobulle(t('gauche.verifier'))}
  >
    <Icone nom="relire" />
  </button>
</div>

<style>
  .entete {
    display: flex;
    flex: none;
    gap: 8px;
    align-items: center;
    padding-inline: 10px;
  }
  .entete h2 {
    flex: 1;
    padding-inline-start: 8px;
  }
  .cherche {
    display: flex;
    flex: 1;
    gap: 8px;
    align-items: center;
    height: 38px;
    padding-inline-start: 11px;
    border-radius: 8px;
    background: var(--champ);
    color: var(--doux);
  }
  .cherche:hover {
    background: var(--haut);
  }
  .cherche:focus-within {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .cherche input {
    flex: 1;
    height: 100%;
    padding: 0 6px 0 0;
    border: 0;
    outline: none;
    background: none;
    color: var(--texte);
    text-overflow: ellipsis;
    user-select: text;
  }
</style>
