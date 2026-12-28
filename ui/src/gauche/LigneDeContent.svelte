<script lang="ts">
  import Icone from '../composants/Icone.svelte'
  import VignetteDuContent from '../composants/VignetteDuContent.svelte'
  import { app } from '../lib/application.svelte'
  import type { Groupe } from '../lib/etat'
  import { bulleSiCoupe, infobulle } from '../lib/infobulle'
  import type { Ligne } from '../lib/lignes'
  import { sousLeNom } from '../lib/textes'
  import { signeDe } from './signe'

  let { c, groupe, choisi }: { c: Ligne; groupe: Groupe; choisi: boolean } = $props()

  const signe = $derived(signeDe(c))
</script>

<div class={['content', { choisi }]}>
  <VignetteDuContent {c} />
  <span class="noms">
    <b class="coupe" data-nom {@attach bulleSiCoupe(c.nom)}>{c.nom}</b>
    <span class="doux petit coupe" data-nom>{sousLeNom(c, groupe, app.lecteur)}</span>
  </span>
  {#if signe}
    <span class={['etat', signe.teinte]} {@attach infobulle(signe.bulle)}>
      {signe.texte ?? ''}
      {#if signe.icone}<Icone nom={signe.icone} taille={14} trait={1.8} />{/if}
    </span>
  {/if}
</div>

<style>
  .content {
    display: flex;
    gap: 12px;
    align-items: center;
    height: 56px;
    padding: 8px;
    border-radius: 9px;
  }
  .content:hover {
    background: var(--survol);
  }
  .content.choisi {
    background: var(--haut);
  }
  .noms {
    display: grid;
    flex: 1;
    line-height: 18px;
  }
  b {
    font-weight: 600;
  }
  .etat {
    display: flex;
    flex: none;
    gap: 4px;
    align-items: center;
    padding-inline-end: 2px;
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .jaune {
    color: var(--jaune);
  }
  .rouge {
    color: var(--rouge);
  }
</style>
