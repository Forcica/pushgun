<script lang="ts">
  import type { LigneComparee } from '../lib/diff'
  import Code from './Code.svelte'

  interface Props {
    lignes: LigneComparee[]
    chemin: string
    cotes?: { moins: string; plus: string } | null
    note?: { titre: string; detail?: string } | undefined
  }
  let { lignes, chemin, cotes = null, note }: Props = $props()
</script>

<div class="texte">
  <p class="tete">
    {#if cotes}
      <span class="moins"><i>−</i>{cotes.moins}</span><span class="plus"><i>+</i>{cotes.plus}</span>
    {:else if note}
      <span>{note.titre}</span>{#if note.detail}<span class="doux detail">{note.detail}</span>{/if}
    {/if}
  </p>
  <Code {lignes} nom={chemin} />
</div>

<style>
  .texte {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
  .tete {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: 4px 20px;
    padding: 20px 24px 8px;
    font-size: 13px;
    font-weight: 600;
  }
  .detail {
    font-weight: 400;
  }
  i {
    margin-inline-end: 8px;
    font-style: normal;
  }
  .moins {
    color: var(--rouge);
  }
  .plus {
    color: var(--vert);
  }
</style>
