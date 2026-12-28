<script lang="ts" generics="T">
  import { untrack, type Snippet } from 'svelte'
  import { cacherInfobulle } from '../lib/infobulle'

  type Source = 'souris' | 'fleche' | 'entree'

  interface Props {
    elements: T[]
    cleDe: (element: T) => string
    hauteurDe: (element: T) => number
    nom: string
    nomLu: (element: T) => string
    choisi: string | null
    atteignable?: (element: T) => boolean
    cochee?: (element: T) => boolean | 'mixed' | undefined
    onchoisir: (element: T, source: Source) => void
    oncocher?: (element: T) => void
    onvisibles?: (elements: T[]) => void
    onhaut?: (element: T) => void
    ligne: Snippet<[T, boolean]>
  }
  let {
    elements,
    cleDe,
    hauteurDe,
    nom,
    nomLu,
    choisi,
    atteignable = () => true,
    cochee,
    onchoisir,
    oncocher,
    onvisibles,
    onhaut,
    ligne,
  }: Props = $props()

  const uid = $props.id()
  const SURPLUS = 8
  let noeud = $state<HTMLDivElement>()
  let vue = $state(0)
  let defilement = $state(0)

  const places = $derived.by(() => {
    const hauteurs = elements.map(hauteurDe)
    const places = new Float64Array(hauteurs.length + 1)
    for (const [i, hauteur] of hauteurs.entries()) places[i + 1] = places[i]! + hauteur
    return places
  })
  const rangs = $derived(new Map(elements.map((e, i) => [cleDe(e), i])))
  function rangA(hauteur: number): number {
    let bas = 0
    let haut = elements.length
    while (bas < haut) {
      const milieu = (bas + haut) >> 1
      if (places[milieu + 1]! <= hauteur) bas = milieu + 1
      else haut = milieu
    }
    return bas
  }
  const premier = $derived(elements[rangA(defilement)])
  $effect(() => {
    if (premier !== undefined) onhaut?.(premier)
  })
  const debut = $derived(Math.max(0, rangA(defilement) - SURPLUS))
  const fin = $derived(Math.min(elements.length, rangA(defilement + vue) + 1 + SURPLUS))
  const visibles = $derived(Array.from({ length: Math.max(0, fin - debut) }, (_, i) => debut + i))

  let curseur = $state<string | null>(null)
  const courant = $derived(rangs.get(curseur ?? '') ?? rangs.get(choisi ?? '') ?? -1)

  let montre: string | null = null
  $effect(() => {
    const rang = choisi === null ? undefined : rangs.get(choisi)
    if (rang === undefined || vue === 0 || montre === choisi) return
    montre = choisi
    untrack(() => {
      curseur = choisi
      montrer(rang)
    })
  })
  $effect(() => {
    if (onvisibles && vue) onvisibles(elements.slice(debut, fin))
  })

  function montrer(rang: number) {
    if (!noeud) return
    const premier = rang > 0 && !atteignable(elements[rang - 1]!) ? rang - 1 : rang
    const haut = places[premier]!
    const bas = places[rang + 1]!
    if (haut < noeud.scrollTop) noeud.scrollTop = haut
    else if (bas > noeud.scrollTop + noeud.clientHeight) noeud.scrollTop = bas - noeud.clientHeight
  }

  function aller(depuis: number, pas: 1 | -1) {
    let rang = Math.max(0, Math.min(elements.length - 1, depuis))
    while (elements[rang] !== undefined && !atteignable(elements[rang]!)) rang += pas
    const element = elements[rang]
    if (element === undefined || rang === courant) return
    curseur = montre = cleDe(element)
    montrer(rang)
    onchoisir(element, 'fleche')
  }

  function touche(evenement: KeyboardEvent) {
    if (evenement.target !== noeud || evenement.ctrlKey || evenement.altKey) return
    const page = Math.max(1, Math.floor(vue / 52) - 1)
    const element = elements[courant]
    if (evenement.key === 'ArrowDown') aller(courant + 1, 1)
    else if (evenement.key === 'ArrowUp') aller(courant - 1, -1)
    else if (evenement.key === 'PageDown') aller(courant + page, 1)
    else if (evenement.key === 'PageUp') aller(courant - page, -1)
    else if (evenement.key === 'Home') aller(0, 1)
    else if (evenement.key === 'End') aller(elements.length - 1, -1)
    else if (evenement.key === ' ' && element !== undefined) oncocher?.(element)
    else if (evenement.key === 'Enter' && element !== undefined) onchoisir(element, 'entree')
    else return
    evenement.preventDefault()
  }

  function cliquer(evenement: MouseEvent) {
    const cible = evenement.target as Element
    const rang = cible.closest<HTMLElement>('[data-rang]')?.dataset.rang
    const element = rang === undefined ? undefined : elements[Number(rang)]
    if (element === undefined) return
    if (cible.closest('[data-coche]')) return oncocher?.(element)
    if (atteignable(element)) curseur = montre = cleDe(element)
    onchoisir(element, 'souris')
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_interactive_supports_focus, a11y_click_events_have_key_events -->
<div
  bind:this={noeud}
  bind:clientHeight={vue}
  class="liste"
  role="listbox"
  aria-label={nom}
  aria-activedescendant={courant >= 0 ? `${uid}-${courant}` : undefined}
  tabindex="0"
  onscroll={(e) => (defilement = e.currentTarget.scrollTop)}
  onkeydown={touche}
  onwheel={cacherInfobulle}
  onclick={cliquer}
>
  <div class="etendue" role="presentation" style:height="{places[elements.length]}px">
    {#each visibles as rang (rang)}
      {const element = $derived(elements[rang]!)}
      {const cle = $derived(cleDe(element))}
      <div
        id="{uid}-{rang}"
        data-rang={rang}
        class={['rang', { courant: rang === courant }]}
        {...atteignable(element)
          ? {
              role: 'option',
              'aria-label': nomLu(element),
              'aria-selected': cle === choisi,
              'aria-checked': cochee?.(element),
              'aria-setsize': elements.length,
              'aria-posinset': rang + 1,
            }
          : { role: 'presentation' }}
        style:height="{hauteurDe(element)}px"
        style:transform="translateY({places[rang]}px)"
      >
        {@render ligne(element, cle === choisi)}
      </div>
    {/each}
  </div>
</div>

<style>
  .liste {
    position: relative;
    height: 100%;
    padding-block-end: 8px;
    overflow-x: hidden;
    overflow-y: auto;
    overscroll-behavior: contain;
    contain: strict;
  }
  .liste:focus-visible {
    outline: none;
  }
  .etendue {
    position: relative;
  }
  .rang {
    position: absolute;
    top: 0;
    inset-inline: 0;
    contain: strict;
  }
  .liste:focus-visible .courant > :global(*) {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
</style>
