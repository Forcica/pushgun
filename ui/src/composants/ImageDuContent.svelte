<script lang="ts">
  import type { Snippet } from 'svelte'
  import { app } from '../lib/application.svelte'
  import type { ImageDessinee } from '../lib/image-dessinee.svelte'
  import { t } from '../lib/textes'
  import Icone from './Icone.svelte'

  interface Props {
    dessinee: ImageDessinee
    choisie?: { nom: string; url: string | null; retirer: () => void } | null
    desactive?: boolean
    children?: Snippet
  }
  let { dessinee, choisie = null, desactive = false, children }: Props = $props()

  const url = $derived(choisie ? choisie.url : dessinee.montree)
</script>

<div class="image">
  <span class="cadre" aria-hidden="true">
    {#if url}<img src={url} alt="" draggable="false" decoding="sync" />{:else}<Icone
        nom="texture"
        taille={24}
        trait={1.2}
      />{/if}
  </span>
  <div class="cote">
    {@render children?.()}
    {#if choisie}
      <p class="doux petit">
        <span class="nom" data-nom>{choisie.nom}</span>
        <button type="button" class="lien" disabled={desactive} onclick={choisie.retirer}>
          {t('ajouter.retirer_image')}
        </button>
      </p>
    {:else}
      <p class="doux petit">
        {dessinee.sans ? t('ajouter.pas_d_image') : t('ajouter.image_dessinee', { outil: app.nom })}
      </p>
      <label>
        <input type="checkbox" disabled={desactive} bind:checked={dessinee.sans} />
        {t('ajouter.sans_image')}
      </label>
    {/if}
  </div>
</div>

<style>
  .image {
    display: flex;
    gap: 16px;
    align-items: center;
  }
  .cadre {
    display: grid;
    flex: none;
    place-items: center;
    width: 112px;
    height: 112px;
    overflow: hidden;
    border-radius: 9px;
    background: var(--champ);
    color: var(--doux);
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .cote {
    display: grid;
    flex: 1;
    gap: 8px;
    justify-items: start;
  }
  label {
    display: flex;
    gap: 9px;
    align-items: center;
  }
  .nom {
    overflow-wrap: anywhere;
  }
</style>
