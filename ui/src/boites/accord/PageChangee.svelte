<script lang="ts">
  import type { ChampChange } from '../../lib/demande'
  import { t } from '../../lib/textes'

  let { champs }: { champs: ChampChange[] } = $props()
</script>

<table>
  <thead>
    <tr>
      <td></td>
      <th scope="col">{t('assistant.avant')}</th>
      <th scope="col">{t('assistant.apres')}</th>
    </tr>
  </thead>
  <tbody>
    {#each champs as { cle, avant, apres } (cle)}
      {const ecritAilleurs = $derived(cle !== 'qui_voit' || undefined)}
      <tr>
        <th scope="row">{t(`fiche.${cle}`)}</th>
        <td class="doux" data-nom={ecritAilleurs}>{avant}</td>
        <td data-nom={ecritAilleurs}>{apres}</td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    border-collapse: separate;
    border-spacing: 0 2px;
  }
  th,
  td {
    padding: 9px 12px;
    background: var(--haut);
    overflow-wrap: anywhere;
    text-align: start;
    vertical-align: top;
  }
  thead :is(th, td) {
    padding-block: 2px;
    background: none;
  }
  tbody th {
    border-radius: 9px 0 0 9px;
  }
  tbody td:last-child {
    border-radius: 0 9px 9px 0;
  }
  th {
    color: var(--doux);
    font-weight: 400;
  }
  td:not([class]):not(:empty) {
    font-weight: 600;
  }
</style>
