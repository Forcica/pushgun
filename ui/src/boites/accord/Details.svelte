<script lang="ts">
  import Chemin from '../../composants/Chemin.svelte'
  import { compteDe, versionDe } from '../../lib/demande'
  import { lisible } from '../../lib/lisible'
  import { t } from '../../lib/textes'
  import type { ActionAssistant } from '../../lib/types'

  let { action }: { action: ActionAssistant } = $props()

  const note = $derived('note' in action ? lisible(action.note).trim() : '')
  const compte = $derived(compteDe(action))
  const version = $derived(versionDe(action))
</script>

{#if note}
  <div class="etiquette">
    <span class="doux">{t('agir.note')}</span>
    <blockquote data-nom>{note}</blockquote>
  </div>
{/if}
{#if action.genre === 'creer' || compte || version}
  <dl>
    {#if action.genre === 'creer'}
      <dt>{t('ajouter.dossier')}</dt>
      <dd><Chemin chemin={action.dossier} /></dd>
      <dt>{t('ajouter.qui_voit')}</dt>
      <dd>{t(`visibilite.${action.visibilite}`)}</dd>
    {/if}
    {#if compte}
      <dt>{t('assistant.fichiers')}</dt>
      <dd>{compte}</dd>
    {/if}
    {#if version}
      <dt>{t('historique.numero')}</dt>
      <dd>{version}</dd>
    {/if}
  </dl>
{/if}

<style>
  blockquote {
    max-height: 110px;
    margin: 0;
    padding: 11px 14px;
    overflow: auto;
    border-radius: 9px;
    background: var(--haut);
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 4px 18px;
    margin: 0;
  }
  dt {
    color: var(--doux);
  }
  dd {
    margin: 0;
  }
</style>
