<script lang="ts">
  import type { Cote, Id, TypeAsset } from '../lib/types'
  import { Miniatures } from '../lib/vignettes.svelte'
  import Icone from './Icone.svelte'

  interface Props {
    id: Id
    type: TypeAsset
    chemin: string
    cote: Cote
    empreinte: string
  }
  let { id, type, chemin, cote, empreinte }: Props = $props()

  const miniatures = new Miniatures(() =>
    type === 'texture' ? [{ id, cote, chemin, empreinte }] : [],
  )
  let ratee = $state<string | null>(null)
  const url = $derived(miniatures.urls[0] ?? null)
</script>

{#if url && url !== ratee}
  <img src={url} alt="" draggable="false" decoding="async" onerror={() => (ratee = url)} />
{:else}
  <span><Icone nom={type} taille={18} /></span>
{/if}

<style>
  img,
  span {
    flex: none;
    width: 38px;
    height: 38px;
    border-radius: 7px;
    background: rgb(255 255 255 / 6%);
  }
  img {
    object-fit: cover;
  }
  span {
    display: grid;
    place-items: center;
    color: var(--clair);
  }
</style>
