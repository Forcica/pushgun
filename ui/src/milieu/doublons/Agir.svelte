<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import Marche from '../../composants/Marche.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import type { Ligne } from '../../lib/lignes'
  import type { RechercheDeDoublons } from '../../lib/recherche.svelte'
  import { avancement, t, taille } from '../../lib/textes'
  import type { Doublons, Erreur, Tache } from '../../lib/types'

  let {
    c,
    recherche,
    resultat,
    tache,
    erreur,
  }: {
    c: Ligne
    recherche: RechercheDeDoublons
    resultat: Doublons
    tache: Tache | null
    erreur: Erreur | null
  } = $props()

  const { connecte } = $derived(app.steam)
  const occupe = $derived(app.contents.situation(c.id) === 'encours')
  const poidsATelecharger = $derived(
    resultat.aTelecharger.reduce((total, x) => total + x.taille, 0),
  )

  const geste = $derived.by(() => {
    if (recherche.fichiers) return 'retirer'
    if (recherche.fait) return c.aPublier > 0 ? 'publier' : null
    if (recherche.lignes.length) return 'retirer'
    return resultat.aTelecharger.length ? 'telecharger' : null
  })

  const identiques = $derived(recherche.groupes.find((g) => g.genre === 'identique')?.fichiers ?? 0)
  const remarques = $derived(
    resultat.illisibles.length > 0 || resultat.aTelecharger.length > 0 || recherche.fichiers > 0,
  )
  const vide = $derived(
    !tache &&
      !recherche.occupe &&
      !recherche.demande &&
      !erreur &&
      !recherche.fait &&
      !remarques &&
      !geste,
  )
</script>

{#snippet telecharger(plein: boolean)}
  <Bouton
    {plein}
    principal={plein}
    large
    desactive={!connecte}
    onclick={() => app.doublons.chercher(c.id, true)}
  >
    {t('doublons.telecharger')}
  </Bouton>
{/snippet}

{#if !vide}
  <div class="agir">
    {#if tache}
      <Marche
        texte={avancement(tache)}
        part={tache.phase === 'telechargement' ? app.taches.part(tache) : null}
        onarreter={tache.annulable ? () => app.envois.annuler(tache) : null}
      />
    {:else if recherche.occupe}
      <Marche
        texte={t(recherche.occupe === 'collection' ? 'doublons.lecture' : 'doublons.retrait')}
      />
    {:else if recherche.demande}
      {#if erreur}<PhraseErreur {erreur} />{/if}
      {#if recherche.changer}
        <Bouton large onclick={() => recherche.abandonner()}>{t('commun.annuler')}</Bouton>
      {/if}
      <Bouton
        plein
        large
        principal
        desactive={!recherche.lien.trim() || !connecte}
        onclick={() => void recherche.donner()}
      >
        {t('doublons.chercher')}
      </Bouton>
    {:else}
      {#if erreur}<PhraseErreur {erreur} />{/if}
      {#if recherche.fait}
        <p role="status">
          {t(recherche.fait.enLigne ? 'doublons.fait.publier' : 'doublons.fait.dossier', {
            n: recherche.fait.n,
          })}
        </p>
      {/if}
      {#if identiques && !recherche.fait}<p>{t('agir.deja_ailleurs', { n: identiques })}</p>{/if}
      {#if remarques}
        <div class="doux">
          {#if resultat.illisibles.length}
            <p>
              {t('doublons.illisibles', { n: resultat.illisibles.length })}
              <button type="button" class="lien" onclick={() => (recherche.bilan = true)}>
                {t('agir.voir')}
              </button>
            </p>
          {/if}
          {#if resultat.aTelecharger.length}
            <p>
              {t('doublons.a_telecharger', {
                n: resultat.aTelecharger.length,
                taille: taille(poidsATelecharger),
              })}
            </p>
          {/if}
          {#if recherche.fichiers}
            <p>{t('doublons.poids', { taille: taille(recherche.poids) })}</p>
            <p>{t('doublons.gardes', { jours: app.reglages.joursSauvegarde })}</p>
          {/if}
        </div>
      {/if}
      {#if resultat.aTelecharger.length && geste !== 'telecharger'}{@render telecharger(false)}{/if}
      {#if geste === 'retirer'}
        <Bouton
          plein
          large
          principal
          ecrit
          desactive={!recherche.fichiers || occupe}
          onclick={() => void app.doublons.retirer(c.id)}
        >
          {recherche.fichiers
            ? t('doublons.retirer', { n: recherche.fichiers })
            : t('doublons.cocher')}
        </Bouton>
      {:else if geste === 'publier'}
        <Bouton
          plein
          large
          principal
          onclick={() => (app.contents.vue(c.id).onglet = 'changements')}
        >
          {t('doublons.fait.aller')}
        </Bouton>
      {:else if geste === 'telecharger'}
        {@render telecharger(true)}
      {/if}
    {/if}
  </div>
{/if}
