<script lang="ts">
  import type { Apercu } from '../lib/types'
  import Son from './Son.svelte'

  let { pistes }: { pistes: { apercu: Apercu; titre: string; detail?: string }[] } = $props()
</script>

<div class="sons">
  {#each pistes as { apercu, titre, detail } (titre)}
    <Son {apercu} {titre} {detail} haute={pistes.length === 1} />
  {/each}
</div>

<style>
  .sons {
    display: grid;
    flex: 1;
    gap: 44px;
    align-content: center;
    min-height: 0;
    padding: 24px;
    overflow: auto;
  }
</style>
