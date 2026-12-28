<script lang="ts">
  import { app } from '../lib/application.svelte'
  import { cheminLisible } from '../lib/lisible'
  import { t } from '../lib/textes'
  import Marche from './Marche.svelte'

  const etape = $derived(app.dossiers.enLecture?.etape)
  const a = $derived(app.dossiers.enLecture?.avancement ?? null)
  const lus = $derived(a !== null && a.dossier === null)
  const plusieurs = $derived(a !== null && a.total > 1)
  const texte = $derived(
    etape === 'ajout' ? t('lecture.ajout') : t(lus ? 'lecture.pages_workshop' : 'lecture.fichiers'),
  )
</script>

<div>
  <Marche {texte} part={a && !lus && plusieurs ? a.fait / a.total : null} />
  <p class="rang petit">
    {#if a?.dossier}
      <span class="coupe" data-nom>{cheminLisible(a.dossier)}</span>
      {#if plusieurs}
        <span class="doux">{t('lecture.rang', { n: a.fait + 1, total: a.total })}</span>
      {/if}
    {/if}
  </p>
  <p class="doux petit">{t('lecture.patience')}</p>
</div>

<style>
  .rang {
    display: flex;
    gap: 12px;
    justify-content: space-between;
    min-height: 1.45em;
    margin-block: 8px 2px;
    font-variant-numeric: tabular-nums;
  }
  .rang > .doux {
    flex: none;
  }
</style>
