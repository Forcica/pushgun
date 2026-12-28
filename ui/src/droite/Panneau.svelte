<script lang="ts">
  import type { Snippet } from 'svelte'
  import { titre as classe } from '../lib/titre'

  interface Props {
    titre: string
    nom?: boolean
    texte?: string | null
    children?: Snippet
    suite?: Snippet
  }
  let { titre, nom = false, texte = null, children, suite }: Props = $props()
</script>

<div class="place">
  <div class="panneau">
    <h2 class={classe(titre)} data-nom={nom || undefined}>{titre}</h2>
    {#if texte}<p class="texte">{texte}</p>{/if}
    {#if children}<ul class="bloc">{@render children()}</ul>{/if}
    {@render suite?.()}
  </div>
</div>

<style>
  .place {
    display: flex;
    flex: 1;
    min-height: 0;
    padding: 24px;
    overflow: auto;
  }
  .panneau {
    width: min(480px, 100%);
    margin: auto;
  }
  h2 {
    font-size: 24px;
  }
  .texte {
    margin-block-start: 7px;
    color: var(--clair);
  }
  ul {
    margin-block-start: 22px;
    padding-block: 6px;
  }
  ul > :global(li) {
    display: flex;
    gap: 16px;
    align-items: center;
    justify-content: space-between;
    min-height: 44px;
    padding: 6px 18px;
  }
  ul > :global(li:has(> .bouton)) {
    padding-inline-end: 8px;
  }
  ul > :global(li > .bouton) {
    flex: none;
    max-width: 60%;
  }
  ul > :global(li > .doux) {
    text-align: end;
  }
</style>
