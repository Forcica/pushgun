<script lang="ts">
  import { cheminLisible, lisible } from '../lib/lisible'
  import { phrasesDErreur } from '../lib/textes'
  import type { Erreur } from '../lib/types'

  let { erreur, role = 'alert' }: { erreur: Erreur; role?: 'alert' | 'status' } = $props()
  const dite = $derived(phrasesDErreur(erreur))
</script>

<div class="copiable" {role}>
  <p>{dite.titre}</p>
  {#if erreur.chemin}<p class="petit" data-nom>{cheminLisible(erreur.chemin)}</p>{/if}
  {#if dite.enLigne}<p class="doux">{dite.enLigne}</p>{/if}
  <p class="doux">{dite.detail}</p>
  {#if erreur.technique}<p class="petit technique" data-nom>{lisible(erreur.technique)}</p>{/if}
</div>

<style>
  div {
    display: grid;
    gap: 2px;
    overflow-wrap: anywhere;
  }
  .technique {
    max-height: 80px;
    margin-block-start: 4px;
    overflow: auto;
    color: var(--doux);
    font-family: var(--code);
    font-size: 12px;
    white-space: pre-wrap;
  }
</style>
