<script lang="ts">
  import { nomDuDossier } from '../lib/chemins'
  import { cheminLisible } from '../lib/lisible'
  import { titre } from '../lib/titre'
  import type { TypeAsset } from '../lib/types'
  import GrandSigne from './GrandSigne.svelte'

  interface Props {
    type: TypeAsset
    chemin: string
    texte: string
    note?: string | null
    format?: string | null
  }
  let { type, chemin, texte, note = null, format = null }: Props = $props()
  const nom = $derived(cheminLisible(nomDuDossier(chemin)))
</script>

<div class="fichier">
  <GrandSigne {type} />
  <h2 class={titre(nom)} data-nom>{nom}</h2>
  <p class="clair">{texte}</p>
  {#if note}<p class="doux">{note}</p>
  {:else if format}<p class="doux" data-nom>{format}</p>{/if}
</div>

<style>
  .fichier {
    display: grid;
    flex: 1;
    align-content: center;
    justify-items: center;
    min-height: 0;
    padding: 24px;
    overflow: auto;
    text-align: center;
  }
  h2 {
    font-size: 22px;
  }
  p {
    max-width: 420px;
    margin-block-start: 6px;
  }
  .clair {
    color: var(--clair);
  }
</style>
