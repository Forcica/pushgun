<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import Bouton from '../../composants/Bouton.svelte'
  import Chemin from '../../composants/Chemin.svelte'
  import Icone from '../../composants/Icone.svelte'
  import LectureDossiers from '../../composants/LectureDossiers.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import { quiDure } from '../../lib/attente'
  import { estDans } from '../../lib/chemins'
  import { Essai } from '../../lib/essai.svelte'
  import { infobulle } from '../../lib/infobulle'
  import { cheminLisible } from '../../lib/lisible'
  import { t } from '../../lib/textes'

  const { reglages } = $derived(app)
  const essai = new Essai()

  const retires = new SvelteSet<string>()
  let connus = $state.raw<string[]>([])
  const lignes = $derived(
    [...new Set([...connus, ...reglages.dossiers])].filter(
      (d) => retires.has(d) || reglages.dossiers.includes(d),
    ),
  )
  function retirerDossier(dossier: string) {
    connus = lignes
    retires.add(dossier)
    app.faire(app.dossiers.changer(reglages.dossiers.filter((d) => d !== dossier)))
  }
  function garderDossier(dossier: string) {
    const gardes = lignes.filter((d) => d === dossier || reglages.dossiers.includes(d))
    retires.delete(dossier)
    app.faire(app.dossiers.changer(gardes))
  }

  let ajout = $state(false)
  function ajouterDossier() {
    return essai.faire(async () => {
      const dossier = await app.fenetre.choisirDossier(
        t('premier.boite_dossier'),
        app.dossiers.deDepart(),
      )
      if (!dossier) return
      retires.delete(dossier)
      ajout = true
      try {
        const lignes = await app.dossiers.proposer([dossier])
        await app.dossiers.suivre(
          [dossier],
          lignes.filter((l) => l.dossier && estDans(dossier, l.dossier)),
        )
      } finally {
        ajout = false
      }
    })
  }
</script>

{#snippet remettre(dossier: string, faire: () => unknown)}
  <button
    type="button"
    class="lien remettre"
    aria-label={t('reglages.remettre_dossier', { dossier: cheminLisible(dossier) })}
    onclick={quiDure(faire)}
  >
    {t('reglages.remettre')}
  </button>
{/snippet}

<div class="etiquette">
  <span>{t('reglages.dossiers')}</span>
  {#if lignes.length}
    <ul class="lignes">
      {#each lignes as dossier (dossier)}
        <li>
          {#if retires.has(dossier)}
            <div class="retire">
              <span class="doux"><Chemin chemin={dossier} /></span>
              <p class="petit" role="status">{t('reglages.retire')}</p>
            </div>
            {@render remettre(dossier, () => garderDossier(dossier))}
          {:else}
            <Chemin chemin={dossier} />
            <button
              type="button"
              class="icone nue"
              aria-label={t('reglages.retirer_dossier', { dossier: cheminLisible(dossier) })}
              onclick={() => retirerDossier(dossier)}
              {@attach infobulle(
                t('reglages.retirer_dossier', { dossier: cheminLisible(dossier) }),
              )}
            >
              <Icone nom="croix" />
            </button>
          {/if}
        </li>
      {/each}
    </ul>
  {:else}
    <p class="doux">{t('reglages.aucun_dossier')}</p>
  {/if}
  {#if essai.erreur}<PhraseErreur erreur={essai.erreur} />{/if}
  {#if ajout}
    <div class="ajout"><LectureDossiers /></div>
  {:else}
    <div><Bouton onclick={ajouterDossier}>{t('reglages.ajouter_dossier')}</Bouton></div>
  {/if}
</div>

{#if app.dossiers.ignores.length}
  <div class="etiquette">
    <span>{t('reglages.ignores')}</span>
    <ul class="lignes">
      {#each app.dossiers.ignores as lien (lien.dossier)}
        {const dossier = $derived(lien.dossier ?? '')}
        <li>
          <Chemin chemin={dossier} />
          {@render remettre(dossier, () => app.faire(app.dossiers.remettre([lien])))}
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .lignes {
    padding-block: 3px;
    border-radius: 9px;
    background: var(--haut);
  }
  li {
    display: flex;
    gap: 8px;
    align-items: center;
    min-height: 36px;
    padding-inline: 12px 4px;
  }
  .ajout {
    margin-block-start: 5px;
  }
  .retire {
    flex: 1;
    padding-block: 5px;
  }
  .remettre {
    flex: none;
    margin-inline-end: 8px;
  }
</style>
