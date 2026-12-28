<script lang="ts">
  import { pourcent } from '../lib/textes'
  import Arreter from './Arreter.svelte'

  interface Props {
    texte: string
    part?: number | null
    poids?: string | null
    petite?: boolean
    onarreter?: (() => unknown) | null
  }
  let { texte, part = null, poids = null, petite = false, onarreter = null }: Props = $props()
</script>

{#snippet mots()}
  <span>{texte}</span>
  {#if poids}<span class="part">{poids}</span>
  {:else if part && !petite}<span class="part" data-nom>{pourcent(part)}</span>{/if}
{/snippet}

<div class="rang">
  <div
    class={['marche', { petite, sans: part === null }]}
    role="progressbar"
    aria-valuemin="0"
    aria-valuemax="100"
    aria-valuenow={part === null ? undefined : Math.floor(part * 100)}
    aria-valuetext={poids ?? undefined}
    aria-label={texte}
    style:--part={part ?? 0}
  >
    <i class={part === null ? 'passe' : 'fleche'}></i>
    <div class="mots">{@render mots()}</div>
    {#if part !== null}
      <div class="mots fait" aria-hidden="true">{@render mots()}</div>
    {/if}
  </div>
  {#if onarreter}<Arreter onclick={onarreter} />{/if}
</div>

<style>
  @property --part {
    syntax: '<number>';
    inherits: true;
    initial-value: 0;
  }
  .rang {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .marche {
    --pointe: 16px;
    --vide: 7px;
    --corps: 9px;
    --bout: calc(var(--part) * (100% - var(--pointe) - var(--vide) - var(--corps)));
    position: relative;
    flex: 1;
    min-height: 50px;
    overflow: hidden;
    border-radius: 10px;
    background: var(--haut);
    font-weight: 650;
    font-variant-numeric: tabular-nums;
    transition: --part 0.25s linear;
  }
  .mots {
    position: relative;
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    min-height: inherit;
    padding: 6px 18px;
    line-height: 18px;
    text-wrap: balance;
  }
  .mots.fait {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background: var(--plein);
    color: var(--encre);
    clip-path: polygon(
      0 0,
      var(--bout) 0,
      calc(var(--bout) + var(--pointe)) 50%,
      var(--bout) 100%,
      0 100%
    );
  }
  .fleche,
  .passe {
    position: absolute;
    inset: 0;
    background: #6b6e77;
    opacity: 0.6;
  }
  .fleche {
    animation: elan 1.1s ease-in-out infinite;
    --debut: calc(var(--bout) + var(--vide));
    clip-path: polygon(
      var(--debut) 0,
      calc(var(--debut) + var(--corps)) 0,
      calc(var(--debut) + var(--corps) + var(--pointe)) 50%,
      calc(var(--debut) + var(--corps)) 100%,
      var(--debut) 100%,
      calc(var(--debut) + var(--pointe)) 50%
    );
  }
  @keyframes elan {
    50% {
      transform: translateX(5px);
    }
  }
  .passe {
    clip-path: polygon(
      0 0,
      var(--corps) 0,
      calc(var(--corps) + var(--pointe)) 50%,
      var(--corps) 100%,
      0 100%,
      var(--pointe) 50%
    );
    animation: traverser 1.8s linear infinite;
  }
  @keyframes traverser {
    from {
      transform: translateX(-28px);
    }
    to {
      transform: translateX(100%);
    }
  }
  .part {
    flex: none;
  }
  .petite {
    --pointe: 12px;
    --vide: 5px;
    --corps: 7px;
    min-height: 38px;
    border-radius: 9px;
    font-size: 13px;
    font-weight: 600;
  }
  .petite .mots {
    padding-inline: 12px;
    line-height: 17px;
  }
  @media (prefers-reduced-motion: reduce) {
    .fleche {
      animation: respirer 1.6s ease-in-out infinite;
    }
    .passe {
      transform: translateX(calc(100% - 40px));
      animation: respirer 1.6s ease-in-out infinite;
    }
  }
</style>
