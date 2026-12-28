<script lang="ts">
  import type { Snippet } from 'svelte'
  import { app } from '../../lib/application.svelte'

  let {
    cle,
    children,
  }: { cle: 'exclureInutiles' | 'discordActif' | 'chercheMaj'; children: Snippet } = $props()
</script>

<label>
  <input
    type="checkbox"
    checked={app.reglages[cle]}
    onchange={(e) => app.faire(app.ecrireReglages({ [cle]: e.currentTarget.checked }))}
  />
  {@render children()}
</label>

<style>
  label {
    display: flex;
    gap: 12px;
    align-items: center;
    min-height: 26px;
  }
</style>
