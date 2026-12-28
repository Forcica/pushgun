<script lang="ts">
  import Chemin from '../../composants/Chemin.svelte'
  import Etat from '../../composants/Etat.svelte'
  import ListeVirtuelle from '../../composants/ListeVirtuelle.svelte'
  import type { RangDeLaDemande } from '../../lib/demande'
  import { bulleSiCoupe } from '../../lib/infobulle'
  import { cheminLisible } from '../../lib/lisible'
  import { t, taille } from '../../lib/textes'

  let { rangs }: { rangs: RangDeLaDemande[] } = $props()

  const HAUTEUR = 34
  const VISIBLES = 6.6

  const nomLu = (r: RangDeLaDemande) => {
    if ('titre' in r) return r.titre
    const chemin = cheminLisible(r.x.chemin)
    return r.ailleurs
      ? t('doublons.ligne', { nom: chemin, ailleurs: r.ailleurs, taille: taille(r.x.taille) })
      : chemin
  }
</script>

<div class="fichiers" style:height="{Math.min(VISIBLES, rangs.length) * HAUTEUR + 12}px">
  <ListeVirtuelle
    elements={rangs}
    cleDe={(r) => r.cle}
    hauteurDe={() => HAUTEUR}
    nom={t('assistant.fichiers')}
    {nomLu}
    atteignable={(r) => 'x' in r}
    choisi={null}
    onchoisir={() => {}}
  >
    {#snippet ligne(r: RangDeLaDemande)}
      {#if 'x' in r}
        <div class="fichier">
          <Chemin chemin={r.x.chemin} />
          {#if r.ailleurs}<span
              class="ailleurs coupe doux petit"
              data-nom
              {@attach bulleSiCoupe(r.ailleurs)}
            >
              {r.ailleurs}
            </span>{/if}
          <span class="doux petit">{taille(r.x.taille)}</span>
          <Etat etat={r.etat} />
        </div>
      {:else}
        <b class="fichier petit">{r.titre}</b>
      {/if}
    {/snippet}
  </ListeVirtuelle>
</div>

<style>
  .fichiers {
    padding: 6px 4px;
    border-radius: 9px;
    background: var(--haut);
    overflow: hidden;
  }
  .fichier {
    display: flex;
    gap: 12px;
    align-items: center;
    height: 34px;
    padding: 0 12px;
    white-space: nowrap;
  }
  .fichier > .doux {
    flex: none;
  }
  .fichier > .ailleurs {
    flex: 0 1 auto;
    max-width: 40%;
  }
</style>
