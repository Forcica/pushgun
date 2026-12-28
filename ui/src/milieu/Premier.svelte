<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import LectureDossiers from '../composants/LectureDossiers.svelte'
  import Marche from '../composants/Marche.svelte'
  import PhraseErreur from '../composants/PhraseErreur.svelte'
  import { app } from '../lib/application.svelte'
  import { estDans } from '../lib/chemins'
  import { Essai } from '../lib/essai.svelte'
  import { cheminLisible } from '../lib/lisible'
  import { liste, t } from '../lib/textes'
  import { titre } from '../lib/titre'

  const connus = $derived(app.reglages.dossiers)
  let enLecture = $state.raw<string[] | null>(null)
  const recherche = $derived(
    !app.premier && app.verification.enCours && app.verification.finies === 0,
  )
  const essai = new Essai()

  async function lire(dossiers: string[]) {
    enLecture = dossiers
    await essai.faire(async () => {
      const lignes = await app.dossiers.proposer(dossiers)
      const dedans = lignes.filter((l) => l.dossier && dossiers.some((d) => estDans(d, l.dossier!)))
      await app.dossiers.suivre(dossiers, dedans)
    })
    enLecture = null
  }
  async function choisir() {
    const dossier = await app.fenetre.choisirDossier(
      t('premier.boite_dossier'),
      app.dossiers.deDepart(),
    )
    if (dossier) await lire([dossier])
  }
</script>

<div class="premier">
  <div class="vide">
    {#if !app.steam.connecte}
      <h1 class={titre(t('premier.sans_steam'))}>{t('premier.sans_steam')}</h1>
      <p class="doux">
        {t(
          app.steam.raison && app.steam.raison !== 'ferme'
            ? `bande.steam_${app.steam.raison}`
            : 'premier.sans_steam_texte',
        )}
      </p>
      <div class="boutons">
        {#if app.ouvertureDeSteam}
          <Marche texte={t('bande.ouverture_steam')} />
        {:else}
          <Bouton plein large onclick={() => app.ouvrirSteam()}>
            {t('bande.ouvrir_steam')}
          </Bouton>
        {/if}
      </div>
    {:else if enLecture || recherche}
      <h1 class={titre(t('lecture.titre'))}>{t('lecture.titre')}</h1>
      <p class="doux">{t('gauche.content')}</p>
      {#if enLecture}<p class="doux" data-nom>{liste(enLecture.map(cheminLisible))}</p>{/if}
      <div class="marche">
        {#if enLecture}<LectureDossiers />{:else}<Marche texte={t('lecture.pages_workshop')} />{/if}
      </div>
    {:else}
      {const accueil = $derived(t(app.premier ? 'premier.titre' : 'premier.rien_titre'))}
      <h1 class={titre(accueil)}>{accueil}</h1>
      <p class="doux">{t('gauche.content')}</p>
      <p class="doux">
        {#if !app.premier}
          {t('premier.rien_texte')}
        {:else if connus.length}
          {t('premier.connus', { n: connus.length, dossiers: liste(connus.map(cheminLisible)) })}
        {:else}
          {t('premier.texte')}
        {/if}
      </p>
      {#if essai.erreur}<div class="erreur"><PhraseErreur erreur={essai.erreur} /></div>{/if}
      <div class="boutons">
        {#if !app.premier}
          <Bouton
            plein
            large
            principal
            ecrit
            onclick={() => (app.boite = { nom: 'ajouter', dossier: null })}
          >
            {t('gauche.nouveau')}
          </Bouton>
          <Bouton large onclick={choisir}>{t('premier.choisir')}</Bouton>
        {:else if connus.length}
          <Bouton plein large principal onclick={() => lire(connus)}>
            {t('premier.utiliser', { n: connus.length })}
          </Bouton>
          <Bouton large onclick={choisir}>{t('premier.autre')}</Bouton>
        {:else}
          <Bouton plein large principal onclick={choisir}>{t('premier.choisir')}</Bouton>
          <Bouton large onclick={() => app.dossiers.commencerSans()}>
            {t('premier.sans_dossier')}
          </Bouton>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .premier {
    display: flex;
    grid-column: 2 / 4;
    min-height: 0;
    overflow: auto;
    border-start-start-radius: 14px;
    background: var(--milieu);
  }
  .vide {
    width: min(500px, calc(100% - 48px));
    margin: auto;
    padding: 24px 0;
  }
  h1 {
    margin-block-end: 10px;
    font-size: 30px;
  }
  p {
    overflow-wrap: anywhere;
  }
  p + p {
    margin-block-start: 8px;
  }
  .erreur {
    margin-block-start: 18px;
  }
  .marche,
  .boutons {
    min-height: 116px;
    margin-block-start: 26px;
  }
  .boutons {
    display: grid;
    gap: 10px;
    align-content: start;
  }
</style>
