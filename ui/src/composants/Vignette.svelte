<script lang="ts">
  import { initiale } from '../lib/lignes'

  interface Props {
    nom: string
    image: string | null
    textures?: string[]
    cote?: number
  }
  let { nom, image, textures = [], cote = 40 }: Props = $props()
  let ratees = $state.raw<string[]>([])

  const bonnes = $derived(textures.filter((url) => !ratees.includes(url)))
  const images = $derived(
    bonnes.length === 4
      ? bonnes
      : [bonnes[0] ?? image].filter((url) => url && !ratees.includes(url)),
  )
</script>

{#if images.length}
  <span
    class={{ quatre: images.length === 4 }}
    aria-hidden="true"
    style:width="{cote}px"
    style:height="{cote}px"
    style:border-radius="{cote < 30 ? 5 : 7}px"
  >
    {#each images as url, i (i)}
      <img
        src={url}
        alt=""
        draggable="false"
        decoding="async"
        onerror={() => (ratees = [...ratees, url!])}
      />
    {/each}
  </span>
{:else}
  <span
    class="lettre"
    aria-hidden="true"
    data-nom
    style:width="{cote}px"
    style:height="{cote}px"
    style:border-radius="{cote < 30 ? 5 : 7}px"
    style:font-size="{Math.round(cote * 0.4)}px"
  >
    {initiale(nom)}
  </span>
{/if}

<style>
  span {
    display: grid;
    flex: none;
    gap: 1px;
    overflow: hidden;
  }
  .quatre {
    grid-template: 1fr 1fr / 1fr 1fr;
  }
  img {
    width: 100%;
    height: 100%;
    min-height: 0;
    object-fit: cover;
  }
  .lettre {
    place-items: center;
    background: var(--choisi);
    color: var(--clair);
    font-weight: 600;
    line-height: 1;
  }
</style>
