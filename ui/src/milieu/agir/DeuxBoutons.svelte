<script lang="ts">
  import type { Snippet } from 'svelte'

  let { children }: { children: Snippet } = $props()
</script>

<div class="rang">{@render children()}</div>

<style>
  .rang {
    display: flex;
    gap: 8px;
  }
  .rang > :global(*) {
    flex: 1 1 auto;
    width: auto;
    padding-inline: 10px;
  }
</style>
