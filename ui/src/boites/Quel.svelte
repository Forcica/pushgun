<script lang="ts">
  import { untrack } from 'svelte'
  import Bouton from '../composants/Bouton.svelte'
  import LectureDossiers from '../composants/LectureDossiers.svelte'
  import ListeEnLigne from '../composants/ListeEnLigne.svelte'
  import PhraseErreur from '../composants/PhraseErreur.svelte'
  import { app } from '../lib/application.svelte'
  import { nomDuDossier } from '../lib/chemins'
  import { Essai } from '../lib/essai.svelte'
  import { parRessemblance } from '../lib/lignes'
  import { cheminLisible } from '../lib/lisible'
  import { t } from '../lib/textes'
  import type { Id } from '../lib/types'
  import Boite from './Boite.svelte'

  let { dossier, ancien }: { dossier: string; ancien: Id | null } = $props()

  let choisi = $state<Id | null>(
    untrack(() => app.dossiers.nouveaux.find((l) => l.dossier === dossier)?.id ?? null),
  )
  let occupe = $state(false)
  const essai = new Essai()

  const possibles = $derived(
    parRessemblance(
      app.contents.lignes.filter((c) => c.id === ancien || (!c.lien && c.dossier === null)),
      dossier,
    ),
  )

  async function lier() {
    if (!choisi || occupe) return
    occupe = true
    const id = choisi
    if (await essai.faire(() => app.dossiers.relier(dossier, id, ancien))) app.boite = null
    else occupe = false
  }
  async function ignorer() {
    if (await essai.faire(() => app.dossiers.ignorer(dossier))) app.boite = null
  }
</script>

<Boite titre={t('quel.titre')}>
  <p>{t('quel.texte', { dossier: cheminLisible(nomDuDossier(dossier)) })}</p>
  <ListeEnLigne contents={possibles} bind:choisi onvalider={() => void lier()} />
  {#if essai.erreur}<PhraseErreur erreur={essai.erreur} />{/if}
  {#if occupe}
    <LectureDossiers />
  {:else if ancien === null}
    <div class="autres">
      <Bouton ecrit onclick={() => (app.boite = { nom: 'ajouter', dossier })}>
        {t('quel.nouveau')}
      </Bouton>
      <Bouton onclick={ignorer}>{t('quel.ignorer')}</Bouton>
    </div>
  {/if}

  {#snippet bas()}
    <Bouton onclick={() => (app.boite = null)}>{t('commun.annuler')}</Bouton>
    <Bouton plein desactive={!choisi} onclick={lier}>{t('quel.choisir')}</Bouton>
  {/snippet}
</Boite>

<style>
  .autres {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
</style>
