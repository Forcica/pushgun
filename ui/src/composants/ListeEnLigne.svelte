<script lang="ts">
  import { app } from '../lib/application.svelte'
  import { bulleSiCoupe } from '../lib/infobulle'
  import { sansAccent, type Ligne } from '../lib/lignes'
  import { dateRelative, enGo, t } from '../lib/textes'
  import type { Id } from '../lib/types'
  import ListeVirtuelle from './ListeVirtuelle.svelte'
  import Marche from './Marche.svelte'
  import Vignette from './Vignette.svelte'

  interface Props {
    contents: Ligne[]
    choisi: Id | null
    onvalider: () => void
  }
  let { contents, choisi = $bindable(), onvalider }: Props = $props()

  let cherche = $state('')
  const vus = $derived.by(() => {
    const mots = sansAccent(cherche)
    return mots ? contents.filter((c) => c.cherche.includes(mots)) : contents
  })
  function chercher(texte: string) {
    cherche = texte
    if (!vus.some((c) => c.id === choisi)) choisi = null
  }
</script>

{#if contents.length}
  <input
    class="champ"
    bind:value={() => cherche, chercher}
    placeholder={t('gauche.rechercher')}
    aria-label={t('gauche.rechercher_content')}
    spellcheck="false"
  />
  <div class="liste">
    {#if vus.length}
      <ListeVirtuelle
        elements={vus}
        cleDe={(c) => c.id}
        hauteurDe={() => 58}
        nom={t('quel.liste')}
        nomLu={(c) => c.nom}
        {choisi}
        onchoisir={(c, source) => {
          if (source === 'entree' && c.id === choisi) onvalider()
          choisi = c.id
        }}
        onvisibles={(ici) =>
          app.contents.demanderImages(ici.filter((c) => !c.image).map((c) => c.id))}
      >
        {#snippet ligne(c: Ligne, pris: boolean)}
          <div class={['content', { pris }]}>
            <Vignette nom={c.nom} image={c.image} />
            <span class="noms">
              <b class="coupe" data-nom {@attach bulleSiCoupe(c.nom)}>{c.nom}</b>
              <span class="doux petit coupe">{dateRelative(c.date, app.maintenant)}</span>
            </span>
            <span class="doux petit">{enGo(c.taille)}</span>
          </div>
        {/snippet}
      </ListeVirtuelle>
    {:else}
      <p class="doux aucun">{t('gauche.rien_trouve')}</p>
    {/if}
  </div>
{:else if app.verification.enCours}
  <Marche texte={t('lecture.pages_workshop')} />
{:else if !app.steam.connecte}
  <p>{t(`bande.steam_${app.steam.raison ?? 'ferme'}`)}</p>
{:else if app.contents.lignes.some((c) => !c.lien)}
  <p>{t('quel.aucun')}</p>
{:else}
  <div>
    <p>{t('quel.compte_vide')}</p>
    <p class="doux">{t('quel.ami')}</p>
  </div>
{/if}

<style>
  .liste {
    height: 304px;
    padding: 6px 6px 0;
    border-radius: 11px;
    background: var(--fond);
    overflow: hidden;
  }
  .content {
    display: flex;
    gap: 12px;
    align-items: center;
    height: 56px;
    padding: 8px 12px 8px 8px;
    border-radius: 9px;
  }
  .content:hover {
    background: var(--survol);
  }
  .content.pris {
    background: var(--choisi);
  }
  .noms {
    display: grid;
    flex: 1;
    line-height: 18px;
  }
  b {
    font-weight: 600;
  }
  .content > .petit {
    flex: none;
  }
  .aucun {
    padding: 14px;
  }
</style>
