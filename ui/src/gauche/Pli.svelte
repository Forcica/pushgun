<script module lang="ts">
  export const PILE = 4
</script>

<script lang="ts">
  import Icone from '../composants/Icone.svelte'
  import VignetteDuContent from '../composants/VignetteDuContent.svelte'
  import { app } from '../lib/application.svelte'
  import type { Repliable } from '../lib/etat'
  import type { Ligne } from '../lib/lignes'
  import { t } from '../lib/textes'

  let { groupe, contents }: { groupe: Repliable; contents: Ligne[] } = $props()

  const ouvert = $derived(app.contents.estOuvert(groupe))
</script>

<div class="pli" data-groupe={groupe} data-ouvert={ouvert}>
  <span>{t(`groupe.pli.${groupe}`, { n: contents.length })}</span>
  {#if groupe === 'jour'}
    <span class="pile">
      {#each contents.slice(0, PILE) as c (c.id)}
        <VignetteDuContent {c} cote={22} />
      {/each}
    </span>
  {/if}
  <span class={['chevron', { ouvert }]}>
    <Icone nom="chevron" />
  </span>
</div>

<style>
  .pli:hover {
    background: var(--survol);
  }
  .pli {
    display: flex;
    gap: 4px;
    align-items: center;
    height: 46px;
    margin-block-start: 10px;
    padding: 0 10px;
    border-radius: 9px;
    color: var(--clair);
  }
  .pli > :first-child {
    flex: 1 0 auto;
    max-width: calc(100% - 20px);
  }
  .pli:has(.pile) > :first-child {
    max-width: calc(100% - 42px);
  }
  .pile {
    display: flex;
    flex: 0 1 auto;
    flex-wrap: wrap;
    justify-content: flex-end;
    height: 26px;
    padding: 2px 6px 2px 12px;
    overflow: hidden;
  }
  .pile::before {
    height: 30px;
    content: '';
  }
  .pile > :global(*) {
    margin: 0 0 8px -6px;
    outline: 2px solid var(--fond);
  }
  .chevron {
    flex: none;
  }
  .ouvert {
    transform: rotate(180deg);
  }
</style>
