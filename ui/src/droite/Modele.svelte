<script lang="ts">
  import Icone from '../composants/Icone.svelte'
  import { nomDuDossier } from '../lib/chemins'
  import { cheminLisible } from '../lib/lisible'
  import { taille, t } from '../lib/textes'
  import { titre } from '../lib/titre'
  import type { Apercu, TypeAsset } from '../lib/types'
  import GrandSigne from './GrandSigne.svelte'

  interface Props {
    type?: TypeAsset
    chemin: string
    connus: { chemin: string; taille: number }[]
    apercu: Apercu | null
    cotes: { titre: string; fichiers: { chemin: string; taille: number }[] }[] | null
    texte: string
    retire: boolean
  }
  let { type = 'modele', chemin, connus, apercu, cotes, texte, retire }: Props = $props()

  const nom = $derived(cheminLisible(nomDuDossier(chemin)))
  const fichiers = $derived(apercu?.modele?.fichiers ?? connus)
  const materiaux = $derived((!retire && apercu?.modele?.materiaux) || [])
  const absents = $derived(materiaux.filter((m) => m.dans === null))
</script>

{#snippet lignes(liste: { chemin: string; taille: number }[])}
  <ul class="bloc">
    {#each liste as f (f.chemin)}
      <li>
        <span data-nom>
          {#each cheminLisible(nomDuDossier(f.chemin)).split(/(?=\.)/) as bout, i (i)}{bout}<wbr
            />{/each}
        </span>
        <span class="doux">{taille(f.taille)}</span>
      </li>
    {/each}
  </ul>
{/snippet}

<div class="modele">
  <div class="dedans">
    <GrandSigne {type} />
    <h2 class={titre(nom)} data-nom>{nom}</h2>
    <p class="clair">{texte}</p>
    {#if cotes}
      <div class="cotes">
        {#each cotes as cote (cote.titre)}
          <div>
            <b>{cote.titre}</b>
            {@render lignes(cote.fichiers)}
          </div>
        {/each}
      </div>
    {:else}
      {@render lignes(fichiers)}
    {/if}
    {#if absents.length}
      <p class="absents">
        <Icone nom="alerte" />{t('apercu.materiaux_absents', { n: absents.length })}
      </p>
      <ul class="absences doux petit copiable" data-nom>
        {#each absents as m (m.chemin)}<li>{cheminLisible(m.chemin)}</li>{/each}
      </ul>
    {:else if materiaux.length}
      <p class="la"><Icone nom="oui" />{t('apercu.materiaux_la', { n: materiaux.length })}</p>
    {/if}
  </div>
</div>

<style>
  .modele {
    display: flex;
    flex: 1;
    min-height: 0;
    padding: 24px;
    overflow: auto;
  }
  .dedans {
    width: min(520px, 100%);
    margin: auto;
  }
  h2 {
    font-size: 22px;
  }
  .clair {
    margin-block: 6px 20px;
    color: var(--clair);
  }
  .bloc {
    padding-block: 5px;
  }
  .bloc li {
    display: flex;
    gap: 10px;
    justify-content: space-between;
    padding: 7px 16px;
  }
  .bloc .doux {
    flex: none;
  }
  .cotes {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px 12px;
  }
  .cotes > div {
    display: grid;
    grid-row: span 2;
    grid-template-rows: subgrid;
    align-items: start;
  }
  .cotes b {
    align-self: end;
  }
  .la,
  .absents {
    display: flex;
    gap: 8px;
    align-items: start;
    margin-block-start: 16px;
  }
  .la {
    color: var(--clair);
  }
  p > :global(svg) {
    margin-block-start: 2px;
  }
  .absents > :global(svg) {
    color: var(--jaune);
  }
  .absences {
    margin-block-start: 6px;
    padding-inline-start: 24px;
    overflow-wrap: anywhere;
  }
</style>
