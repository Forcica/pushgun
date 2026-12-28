<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import { app } from '../lib/application.svelte'
  import { infobulle } from '../lib/infobulle'
  import { retenir } from '../lib/retenue.svelte'
  import { t } from '../lib/textes'

  interface Props {
    plein?: boolean
    desactive?: boolean
    ecrit?: boolean
    large?: boolean
    tout?: boolean
    suite?: string | null
    principal?: boolean
    nouveau?: boolean
    occupe?: boolean
    bulle?: string | null
    noeud?: HTMLButtonElement
    onclick: () => unknown
    children: Snippet
  }
  let {
    plein = false,
    desactive = false,
    ecrit = false,
    large = false,
    tout = false,
    suite = null,
    principal = false,
    nouveau = false,
    occupe = false,
    bulle = null,
    noeud = $bindable(),
    onclick,
    children,
  }: Props = $props()

  const retenue = retenir(untrack(() => large || nouveau))
  const interdit = $derived(app.lecture && ecrit)

  let attend = $state(false)
  const pris = $derived(occupe || attend)

  function cliquer(evenement: MouseEvent) {
    if (interdit || pris || evenement.detail > 1) return
    const reponse = onclick()
    if (!(reponse instanceof Promise)) return
    attend = true
    void reponse.finally(() => (attend = false))
  }
</script>

<button
  bind:this={noeud}
  type="button"
  class={['bouton', { plein, large, tout }]}
  data-principal={principal || undefined}
  disabled={(desactive || retenue.eteint) && !interdit}
  data-retenu={retenue.eteint || undefined}
  aria-disabled={interdit || undefined}
  aria-busy={pris || undefined}
  {...interdit && { 'aria-description': t('commun.mode_lecture') }}
  onclick={cliquer}
  {@attach infobulle(interdit ? t('commun.mode_lecture') : bulle)}
>
  <span>{@render children()}</span>{#if suite}{' '}<small>{suite}</small>{/if}
</button>

<style>
  .bouton {
    display: inline-flex;
    flex: 0 1 auto;
    gap: 14px;
    align-items: center;
    justify-content: center;
    min-height: 38px;
    padding: 8px 16px;
    border-radius: 9px;
    background: var(--haut);
    font-weight: 500;
    line-height: 20px;
    text-align: center;
    min-width: min-content;
    overflow-wrap: break-word;
    text-wrap: balance;
  }
  .bouton:hover {
    background: var(--fort);
  }
  .bouton:active {
    background: var(--choisi);
  }
  span {
    display: inline-flex;
    gap: 8px;
    align-items: center;
  }
  small {
    flex: none;
    font-size: 13px;
    font-weight: 500;
    opacity: 0.68;
  }
  .tout,
  .large {
    min-width: 0;
    width: 100%;
  }
  .large {
    justify-content: space-between;
    min-height: 44px;
    padding-inline: 18px;
    border-radius: 10px;
    text-align: start;
  }
  .plein {
    --attente: var(--encre);
    background: var(--plein);
    color: var(--encre);
    font-weight: 650;
  }
  .large.plein {
    min-height: 50px;
    font-size: 15.5px;
  }
  .plein:hover {
    background: #fff;
  }
  .plein:active {
    background: #d9dadd;
  }
  .bouton:is(:disabled, [aria-disabled]) {
    background: var(--haut);
    color: var(--clair);
  }
</style>
