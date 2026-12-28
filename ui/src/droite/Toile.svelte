<script module lang="ts">
  import type { Apercu } from '../lib/types'

  export interface Couche {
    apercu: Apercu
    titre: string
    detail?: string
    pris?: boolean
  }
  const barre = $state({ part: 50 })
</script>

<script lang="ts">
  import Icone from '../composants/Icone.svelte'
  import { cadrer, cadrerDeux, type Cadre, type Dimensions } from '../lib/cadre'
  import { pourcent, t } from '../lib/textes'

  let { couches }: { couches: Couche[] } = $props()

  let place = $state<Dimensions>({ largeur: 0, hauteur: 0 })
  let mesurees = $state.raw<Record<string, Dimensions>>({})

  const dimensionsDe = ({ apercu }: Couche): Dimensions | null =>
    apercu.largeur && apercu.hauteur
      ? { largeur: apercu.largeur, hauteur: apercu.hauteur }
      : (mesurees[apercu.url ?? ''] ?? null)
  const cadres = $derived.by((): (Cadre | null)[] => {
    if (!place.largeur) return couches.map(() => null)
    const [a, b] = couches.map(dimensionsDe)
    if (a && b) return cadrerDeux(a, b, place)
    return [a, b].slice(0, couches.length).map((d) => (d ? cadrer(d, place) : null))
  })
  const deux = $derived(couches.length === 2)

  let noeud: HTMLElement
  let saisie = $state(false)
  function poser(part: number) {
    barre.part = Math.max(0, Math.min(100, part))
  }
  function glisser(evenement: PointerEvent) {
    const { left, width } = noeud.getBoundingClientRect()
    poser(((evenement.clientX - left) / width) * 100)
  }
  function saisir(evenement: PointerEvent) {
    if (!deux || evenement.button !== 0) return
    saisie = true
    noeud.setPointerCapture(evenement.pointerId)
    glisser(evenement)
  }
  function touche(evenement: KeyboardEvent) {
    const pas = evenement.shiftKey ? 10 : 2
    const but = {
      ArrowLeft: barre.part - pas,
      ArrowRight: barre.part + pas,
      PageDown: barre.part - 10,
      PageUp: barre.part + 10,
      Home: 0,
      End: 100,
    }[evenement.key]
    if (but === undefined) return
    evenement.preventDefault()
    poser(but)
  }
  const decoupe = (rang: number) => {
    if (!deux) return undefined
    return rang === 0 ? `inset(0 ${100 - barre.part}% 0 0)` : `inset(0 0 0 ${barre.part}%)`
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  bind:this={noeud}
  bind:clientWidth={null, (n) => (place = { ...place, largeur: n ?? 0 })}
  bind:clientHeight={null, (n) => (place = { ...place, hauteur: n ?? 0 })}
  class={['toile', { deux, saisie }]}
  onpointerdown={saisir}
  onpointermove={(e) => saisie && glisser(e)}
  onpointerup={() => (saisie = false)}
  onpointercancel={() => (saisie = false)}
>
  {#each couches as { apercu, titre, detail, pris }, i (i)}
    {const cadre = $derived(cadres[i])}
    <div class={['couche', { droite: i === 1 }]} style:clip-path={decoupe(i)}>
      {#if apercu.url}
        <img
          class={{ nette: cadre?.nette }}
          src={apercu.url}
          alt=""
          draggable="false"
          style:width={cadre && `${cadre.largeur}px`}
          style:height={cadre && `${cadre.hauteur}px`}
          style:visibility={cadre ? undefined : 'hidden'}
          onload={(e) => {
            const { naturalWidth: largeur, naturalHeight: hauteur } =
              e.currentTarget as HTMLImageElement
            mesurees = { ...mesurees, [apercu.url!]: { largeur, hauteur } }
          }}
        />
      {:else}
        <div class="sans">
          <p>{t('apercu.sans_image')}</p>
          {#if apercu.format}<p class="doux petit" data-nom>{apercu.format}</p>{/if}
        </div>
      {/if}
      <div class={['pastille', { pris }]}>
        {#if pris}<Icone nom="oui" />{/if}
        <span>{titre}</span>
        {#if detail}<span class="doux">{detail}</span>{/if}
      </div>
    </div>
  {/each}
  {#if deux}
    <div
      class="barre"
      style:left="{barre.part}%"
      role="slider"
      tabindex="0"
      aria-label={t('apercu.comparer')}
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={Math.round(barre.part)}
      aria-valuetext={t('apercu.part_en_ligne', { part: pourcent(barre.part / 100) })}
      onkeydown={touche}
    >
      <span class="poignee"><Icone nom="glisser" taille={22} trait={1.8} /></span>
    </div>
  {/if}
</div>

<style>
  .toile {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .deux {
    cursor: ew-resize;
    touch-action: none;
  }
  .couche {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    place-content: center;
    overflow: hidden;
  }
  img {
    max-width: none;
    background: repeating-conic-gradient(#232429 0 25%, #18191c 0 50%) 50% 50% / 24px 24px;
  }
  .nette {
    image-rendering: pixelated;
  }
  .sans {
    display: grid;
    gap: 4px;
    padding: 20px;
    text-align: center;
  }
  .pastille {
    position: absolute;
    top: 18px;
    left: 18px;
    display: flex;
    flex-wrap: wrap;
    gap: 0 8px;
    align-items: center;
    max-width: calc(100% - 36px);
    padding: 7px 12px;
    border-radius: 7px;
    background: var(--encre);
    font-size: 13px;
    line-height: 18px;
  }
  .deux .pastille {
    max-width: calc(50% - 24px);
  }
  .droite .pastille {
    right: 18px;
    left: auto;
  }
  .pastille > :not(.doux) {
    font-weight: 600;
  }
  .pris {
    background: var(--plein);
    color: var(--encre);
  }
  .pris .doux {
    color: #5b5d64;
  }
  .barre {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    margin-left: -1px;
    background: #fff;
  }
  .barre:focus-visible {
    outline: none;
  }
  .poignee {
    position: absolute;
    top: 50%;
    left: 50%;
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    margin: -23px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 2px 10px #0006;
    color: var(--encre);
  }
  .barre:focus-visible .poignee {
    outline: 2px solid #fff;
    outline-offset: 3px;
    box-shadow: 0 0 0 3px var(--encre);
  }
</style>
