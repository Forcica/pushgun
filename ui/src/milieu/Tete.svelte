<script lang="ts">
  import Icone from '../composants/Icone.svelte'
  import { app } from '../lib/application.svelte'
  import { quiDure } from '../lib/attente'
  import { bulleSiCoupe, infobulle } from '../lib/infobulle'
  import type { Ligne } from '../lib/lignes'
  import { phraseDEtat, t } from '../lib/textes'
  import { titre } from '../lib/titre'

  let { c }: { c: Ligne } = $props()

  const phrase = $derived(
    phraseDEtat(c, app.contents.situation(c.id), {
      tache: app.taches.de(c.id),
      fini: app.taches.fini(c.id),
      aChoisir: app.lectures.typesAChoisir(c.id),
      fichiersAChoisir: c.lien ? 0 : app.lectures.choix.de(c.id).fichiers,
      lecteur: app.lecteur,
    }),
  )
  const aUnDossier = $derived(c.dossier !== null && c.etat !== 'dossier_absent')
</script>

<header>
  <h1
    class={[titre(c.nom), 'deux-lignes', { long: c.nom.length > 20 }]}
    data-nom
    {@attach bulleSiCoupe(c.nom)}
  >
    {c.nom}
  </h1>
  {#if !c.lien}
    {#if aUnDossier}
      <button
        type="button"
        class="icone"
        aria-label={t('entete.dossier')}
        onclick={quiDure(() => app.faire(app.moteur.ouvrirDossier(c.id)))}
        {@attach infobulle(t('entete.dossier'))}
      >
        <Icone nom="dossier" />
      </button>
    {/if}
    <button
      type="button"
      class="icone"
      aria-label={t('entete.workshop')}
      onclick={quiDure(() => app.faire(app.moteur.ouvrirPage(c.id)))}
      {@attach infobulle(t('entete.workshop'))}
    >
      <Icone nom="page" />
    </button>
  {/if}
  <p>{phrase}</p>
</header>

<style>
  header {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: 0 8px;
    align-items: center;
    padding: 20px 20px 0 24px;
  }
  h1 {
    flex: 1 1 0;
    min-height: 38px;
    align-content: center;
    font-size: 25px;
  }
  .long {
    font-size: 20px;
  }
  p {
    flex: 1 0 100%;
    color: var(--clair);
  }
  .icone {
    background: var(--haut);
  }
</style>
