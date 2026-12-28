<script lang="ts">
  import { app } from '../lib/application.svelte'
  import { infobulle } from '../lib/infobulle'
  import type { Info } from '../lib/infos'
  import type { Ligne } from '../lib/lignes'
  import { enGo, t, taille } from '../lib/textes'

  let { c, infos = [] }: { c: Ligne; infos?: Info[] } = $props()

  const SEUIL = 0.9
  const plein = $derived(c.taille > app.limite * SEUIL)
  const trop = $derived(c.taille > app.limite)
  const limite = $derived(taille(app.limite))
</script>

{#if infos.length || c.taille > 0}
  <footer>
    {#each infos as { valeur, legende, nom }, i (i)}
      <div class={{ nom }}>
        <b class={{ coupe: nom }} data-nom={nom}>{valeur}</b>
        <span class={['doux', { coupe: nom }]} data-nom={nom}>{legende}</span>
      </div>
    {/each}
    {#if c.taille > 0}
      <div {@attach infobulle(t(plein ? 'entete.presque_plein' : 'entete.limite', { limite }))}>
        <b class={{ plein, trop }}>{t('entete.taille', { taille: enGo(c.taille), limite })}</b>
        <span class="doux">{t('info.content')}</span>
      </div>
    {/if}
  </footer>
{/if}

<style>
  footer {
    display: flex;
    flex: none;
    gap: 34px;
    align-items: center;
    min-height: 76px;
    padding: 10px 24px;
    background: var(--fond);
    container-type: inline-size;
  }
  div {
    flex: 0 1 auto;
    min-width: min-content;
    line-height: 18px;
  }
  .nom {
    flex-shrink: 4;
    min-width: 0;
    max-width: 40%;
  }
  @container (width < 540px) {
    div {
      margin-inline-end: -14px;
    }
    .nom {
      display: none;
    }
  }
  b,
  span {
    display: block;
  }
  b {
    font-weight: 600;
  }
  span {
    font-size: 12.5px;
  }
  .plein {
    color: var(--jaune);
  }
  .trop {
    color: var(--rouge);
  }
</style>
