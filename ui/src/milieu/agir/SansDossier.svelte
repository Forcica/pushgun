<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import { nomPourWindows } from '../../lib/chemins'
  import { etatConnu } from '../../lib/etat'
  import type { Ligne } from '../../lib/lignes'
  import { cheminLisible } from '../../lib/lisible'
  import { t } from '../../lib/textes'
  import type { Erreur } from '../../lib/types'

  interface Props {
    c: Ligne
    situation: 'nouveau' | 'distant' | 'dossier'
    erreur: Erreur | null
  }
  let { c, situation, erreur }: Props = $props()

  const { connecte } = $derived(app.steam)
  const dossierNeuf = $derived(nomPourWindows(c.titreWorkshop))
  const vide = $derived(etatConnu(c) === 'dossier_vide')
</script>

{#if situation === 'nouveau'}
  <Bouton large ecrit onclick={() => (app.boite = { nom: 'ajouter', dossier: c.dossier })}>
    {t('quel.nouveau')}
  </Bouton>
  <Bouton
    plein
    large
    principal
    onclick={() => (app.boite = { nom: 'quel', dossier: c.dossier!, ancien: null })}
  >
    {t('agir.deja_en_ligne')}
  </Bouton>
{:else if situation === 'distant'}
  {#if erreur}<PhraseErreur {erreur} />{/if}
  <p class="doux">
    {dossierNeuf ? t('agir.dossier_cree', { nom: dossierNeuf }) : t('agir.dossier_cree_sans_nom')}
  </p>
  <Bouton large onclick={() => app.dossiers.montrer(c.id)}>{t('agir.deja_son_dossier')}</Bouton>
  <Bouton
    plein
    large
    principal
    ecrit
    desactive={!connecte}
    onclick={() => app.envois.telechargerDans(c.id)}
  >
    {t('agir.telecharger_dans')}
  </Bouton>
{:else}
  {#if erreur}
    <PhraseErreur {erreur} />
  {:else}
    <p class="doux chemin">
      {t(vide ? 'agir.dossier_vide' : 'agir.dossier_absent', {
        dossier: cheminLisible(c.dossier ?? ''),
      })}
    </p>
  {/if}
  {#if vide}
    <Bouton large ecrit desactive={!connecte} onclick={() => app.envois.telecharger([c.id])}>
      {t('agir.telecharger_ici')}
    </Bouton>
  {/if}
  <Bouton plein large principal onclick={() => app.dossiers.montrer(c.id)}>
    {t('agir.choisir_dossier')}
  </Bouton>
{/if}

<style>
  .chemin {
    overflow-wrap: anywhere;
  }
</style>
