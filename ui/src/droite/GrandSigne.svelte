<script lang="ts">
  import Icone from '../composants/Icone.svelte'
  import type { TypeAsset } from '../lib/types'

  let { type }: { type: TypeAsset } = $props()
</script>

<span><Icone nom={type} taille={40} trait={1.2} /></span>

<style>
  span {
    display: grid;
    place-items: center;
    width: 92px;
    height: 92px;
    margin-block-end: 20px;
    border-radius: 20px;
    background: var(--milieu);
    color: var(--clair);
  }
</style>
