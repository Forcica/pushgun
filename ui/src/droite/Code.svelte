<script lang="ts">
  import type { LigneComparee } from '../lib/diff'
  import { cheminLisible, codeLisible } from '../lib/lisible'
  import { t } from '../lib/textes'

  let { lignes, nom }: { lignes: LigneComparee[]; nom: string } = $props()

  const PLAFOND = 2000
  const MOTS = { '+': 'plus', '-': 'moins', ' ': '' }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  class="code copiable"
  dir="ltr"
  tabindex="0"
  role="region"
  aria-label={cheminLisible(nom)}
  data-nom
>
  {#each lignes.slice(0, PLAFOND) as l, i (i)}
    <div class={MOTS[l.signe]}>
      <span>{l.numero ?? ''}</span><span>{l.signe}</span><span>{codeLisible(l.texte)}</span>
    </div>
  {/each}
</div>
{#if lignes.length > PLAFOND}
  <p class="doux">{t('apercu.autres_lignes', { n: lignes.length - PLAFOND })}</p>
{/if}

<style>
  .code {
    flex: 1;
    min-height: 0;
    padding: 8px 0 16px;
    overflow: auto;
    font: 13.5px/22px var(--code);
  }
  .code > div {
    display: grid;
    grid-template-columns: 52px 22px auto;
    width: max-content;
    min-width: 100%;
    min-height: 22px;
    padding-inline-end: 24px;
    white-space: normal;
  }
  span {
    white-space: pre;
  }
  .code > div > :first-child {
    padding-inline-end: 12px;
    color: #84868e;
    text-align: end;
    user-select: none;
  }
  .plus {
    background: #14291f;
  }
  .moins {
    background: #2e1a1b;
  }
  p {
    padding: 8px 24px;
  }
</style>
