<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { ClassValue } from 'svelte/elements'
  import { cacherInfobulle, infobulle } from '../lib/infobulle'
  import Icone from './Icone.svelte'

  interface Props {
    nom: string
    entrees: { cle: string; texte: string; faire: () => void }[]
    choisie?: string
    classe: ClassValue
    bulle?: boolean
    children: Snippet
  }
  let { nom, entrees, choisie, classe, bulle = false, children }: Props = $props()

  const uid = $props.id()
  let bouton: HTMLButtonElement
  let menu: HTMLDivElement
  let ouvert = $state(false)

  function placer(evenement: ToggleEvent) {
    ouvert = evenement.newState === 'open'
    if (ouvert) cacherInfobulle()
  }
  function ancrer(evenement: ToggleEvent) {
    placer(evenement)
    if (!ouvert) return
    const { left, width, bottom } = bouton.getBoundingClientRect()
    const place = innerWidth - menu.offsetWidth - 8
    menu.style.left = `${Math.max(8, Math.min(place, left + (width - menu.offsetWidth) / 2))}px`
    menu.style.top = `${bottom + 6}px`
  }
  const enPremier = (oui: boolean) => (noeud: Element) => {
    noeud.toggleAttribute('autofocus', oui)
  }
  function touche(evenement: KeyboardEvent) {
    if (evenement.key === 'Tab') menu.hidePopover()
    const lignes = [...menu.querySelectorAll('button')]
    const rang = lignes.indexOf(document.activeElement as HTMLButtonElement)
    const but = { ArrowDown: rang + 1, ArrowUp: rang - 1, Home: 0, End: -1 }[evenement.key]
    if (but === undefined) return
    evenement.preventDefault()
    lignes.at(but % lignes.length)!.focus()
  }
</script>

<button
  bind:this={bouton}
  type="button"
  class={classe}
  popovertarget={uid}
  aria-haspopup="menu"
  aria-expanded={ouvert}
  aria-label={nom}
  {@attach infobulle(ouvert || !bulle ? null : nom)}
>
  {@render children()}
</button>
<div
  bind:this={menu}
  id={uid}
  popover="auto"
  role="menu"
  tabindex="-1"
  aria-label={nom}
  onbeforetoggle={placer}
  ontoggle={ancrer}
  onkeydown={touche}
>
  {#each entrees as { cle, texte, faire }, i (cle)}
    {const prise = $derived(cle === choisie)}
    <button
      type="button"
      role={choisie === undefined ? 'menuitem' : 'menuitemradio'}
      aria-checked={choisie === undefined ? undefined : prise}
      class={{ prise }}
      tabindex="-1"
      onclick={() => {
        menu.hidePopover()
        faire()
      }}
      {@attach enPremier(choisie === undefined ? i === 0 : prise)}
    >
      {#if choisie !== undefined}
        <span class="coche">
          {#if prise}<Icone nom="oui" />{/if}
        </span>
      {/if}
      {texte}
    </button>
  {/each}
</div>

<style>
  [role='menu'] {
    position: fixed;
    inset: auto;
    max-width: calc(100vw - 16px);
    margin: 0;
    padding: 6px;
    border: 0;
    border-radius: 11px;
    background: var(--choisi);
    box-shadow: 0 18px 50px #000b;
    color: var(--texte);
    font: 14px/1.4 var(--systeme);
  }
  [role^='menuitem'] {
    display: flex;
    gap: 10px;
    align-items: center;
    width: 100%;
    min-height: 37px;
    padding: 8px 14px 8px 10px;
    border-radius: 7px;
  }
  [role^='menuitem']:hover {
    background: var(--survol);
  }
  [role^='menuitem']:focus-visible {
    outline-offset: -2px;
  }
  .prise {
    background: var(--fort);
    font-weight: 600;
  }
  .coche {
    flex: none;
    width: 16px;
  }
</style>
