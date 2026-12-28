<script lang="ts">
  import { app } from '../../lib/application.svelte'
  import type { Ligne } from '../../lib/lignes'
  import { noteRecue, t } from '../../lib/textes'
  import AnciensGardes from './AnciensGardes.svelte'

  let { c }: { c: Ligne } = $props()

  const recue = $derived(app.lectures.versions.get(c.id)?.find((v) => v.enLigne && v.note) ?? null)
  const restent = $derived(app.contents.situation(c.id) === 'telecharger' && c.aPublier > 0)
  const remplace = $derived(app.envois.remplacera(c.id))
</script>

{#if recue || restent || remplace}
  <div class="doux">
    {#if recue}<p class="note">{noteRecue(recue, app.moi)}</p>{/if}
    {#if restent}<p>{t('agir.changements_restent', { n: c.aPublier })}</p>{/if}
    {#if remplace}<AnciensGardes />{/if}
  </div>
{/if}

<style>
  .note {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
  }
</style>
