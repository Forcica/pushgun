<script lang="ts">
  import { app } from '../lib/application.svelte'
  import type { Onglet } from '../lib/application/contents.svelte'
  import { infobulle } from '../lib/infobulle'
  import { langue } from '../lib/langue.svelte'
  import type { Ligne } from '../lib/lignes'
  import type { ListeDuContent } from '../lib/liste.svelte'
  import { choixVoulu } from '../lib/retenue.svelte'
  import { nombre, t } from '../lib/textes'
  import Agir from './agir/Agir.svelte'
  import Changements from './changements/Changements.svelte'
  import Doublons from './doublons/Doublons.svelte'
  import Fiche from './Fiche.svelte'
  import Historique from './Historique.svelte'
  import Tete from './Tete.svelte'

  let { c, liste }: { c: Ligne; liste: ListeDuContent } = $props()

  const vue = $derived(app.contents.vue(c.id))
  const brouillon = $derived(c.lien ? null : app.lectures.brouillons.de(c.id))
  const onglets = $derived.by((): Onglet[] => {
    if (c.lien) return ['changements']
    const comparable = c.dossier !== null && app.contents.situation(c.id) !== 'dossier'
    return comparable
      ? ['changements', 'historique', 'fiche', 'doublons']
      : ['changements', 'historique', 'fiche']
  })
  $effect(() => {
    if (!onglets.includes(vue.onglet)) vue.onglet = 'changements'
  })
  let noeuds = $state<Partial<Record<Onglet, HTMLButtonElement>>>({})

  function ouvrir(onglet: Onglet) {
    if (onglet === vue.onglet) return
    choixVoulu()
    vue.onglet = onglet
  }
  function touche(evenement: KeyboardEvent) {
    const pas = { ArrowRight: 1, ArrowLeft: -1 }[evenement.key]
    if (!pas) return
    evenement.preventDefault()
    const rang = (onglets.indexOf(vue.onglet) + pas + onglets.length) % onglets.length
    ouvrir(onglets[rang]!)
    noeuds[vue.onglet]?.focus()
  }

  function tenir(noeud: HTMLElement) {
    void [langue.code, liste.changements.length, onglets, brouillon?.change]
    for (const place of ['', 'serre', 'deux-lignes']) {
      noeud.dataset.place = place
      if (noeud.scrollWidth <= noeud.clientWidth) break
    }
  }
</script>

<section class="milieu">
  <Tete {c} />
  <div class="onglets" role="tablist" tabindex="-1" onkeydown={touche} {@attach tenir}>
    {#each onglets as onglet (onglet)}
      <button
        bind:this={noeuds[onglet]}
        type="button"
        role="tab"
        aria-selected={vue.onglet === onglet}
        tabindex={vue.onglet === onglet ? 0 : -1}
        onclick={() => ouvrir(onglet)}
      >
        <span>
          {t(`milieu.${onglet}`)}
        </span>{#if onglet === 'changements' && liste.changements.length}<span class="compte">
            {nombre(liste.changements.length)}
          </span>{/if}{#if onglet === 'fiche' && brouillon?.change}<span
            class="point"
            role="img"
            aria-label={t('fiche.pas_enregistre')}
            {@attach infobulle(t('fiche.pas_enregistre'))}
          ></span>{/if}
      </button>
    {/each}
  </div>
  {#if vue.onglet === 'historique'}
    <Historique {c} />
  {:else if vue.onglet === 'fiche'}
    <Fiche {c} />
  {:else if vue.onglet === 'doublons'}
    <Doublons {c} />
  {:else}
    <Changements {c} {liste} />
    <Agir {c} {liste} />
  {/if}
</section>

<style>
  .milieu {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
    border-start-start-radius: 14px;
    background: var(--milieu);
  }
  .onglets {
    display: flex;
    flex: none;
    gap: 16px;
    margin: 20px 20px 12px 24px;
  }
  button {
    position: relative;
    flex: none;
    padding: 2px 0;
    border-radius: 4px;
    color: var(--doux);
    font-weight: 500;
    white-space: nowrap;
  }
  button:hover {
    color: var(--texte);
  }
  [aria-selected='true'] {
    color: #fff;
    font-weight: 600;
  }
  @media (width < 1300px) {
    .onglets {
      gap: 10px;
      font-size: 13px;
    }
  }
  @media (width < 1200px) {
    .onglets {
      gap: 7px;
    }
  }
  .onglets:global([data-place='serre']) {
    gap: 6px;
    font-size: 12px;
  }
  .onglets:global([data-place='deux-lignes']) {
    flex-wrap: wrap;
    gap: 6px 16px;
  }
  .point {
    position: absolute;
    inset-block-start: 2px;
    inset-inline-start: 100%;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--jaune);
  }
  .compte {
    display: inline-block;
    margin-inline-start: 6px;
    padding: 1px 7px;
    border-radius: 9px;
    background: var(--texte);
    color: var(--fond);
    font-size: 12px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    line-height: 16px;
  }
  button:not([aria-selected='true']) .compte {
    background: var(--fort);
    color: var(--texte);
  }
</style>
