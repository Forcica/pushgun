<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import LectureDossiers from '../../composants/LectureDossiers.svelte'
  import Marche from '../../composants/Marche.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import type { Ligne } from '../../lib/lignes'
  import type { ListeDuContent } from '../../lib/liste.svelte'
  import { Probleme } from '../../lib/probleme.svelte'
  import { avancement, boutonDuTelechargement, estDe, t, taille } from '../../lib/textes'
  import Choisir from './Choisir.svelte'
  import Echec from './Echec.svelte'
  import NoteEnLigne from './NoteEnLigne.svelte'
  import Publier from './Publier.svelte'
  import Remettre from './Remettre.svelte'
  import RetraitRefuse from './RetraitRefuse.svelte'
  import SansDossier from './SansDossier.svelte'
  import SuivreLeConseil from './SuivreLeConseil.svelte'

  let { c, liste }: { c: Ligne; liste: ListeDuContent } = $props()

  const { situation } = $derived(liste)
  const { connecte } = $derived(app.steam)
  const tache = $derived(app.taches.de(c.id))
  const probleme = new Probleme(() => c)
  const { erreur, retrait } = $derived(probleme)

  const conseil = $derived.by(() => {
    const choix = app.lectures.choix.de(c.id)
    return c.raisonConseil && choix.intact ? choix.conseil : null
  })
  const aTelecharger = $derived(c.aTelecharger || (liste.lue ? liste.poids : 0))
</script>

{#if app.dossiers.liaisons.has(c.id)}
  <div class="agir"><LectureDossiers /></div>
{:else if situation === 'encours' && tache}
  <div class="agir">
    <Marche
      texte={avancement(tache)}
      part={app.taches.part(tache)}
      onarreter={tache.annulable ? () => app.envois.annuler(tache) : null}
    />
  </div>
{:else if situation === 'echec' || situation === 'erreur'}
  <div class="agir"><Echec {c} {probleme} /></div>
{:else if situation === 'suspens' && erreur}
  <div class="agir"><PhraseErreur {erreur} role="status" /></div>
{:else if situation === 'nouveau' || situation === 'distant' || situation === 'dossier'}
  {#key situation}
    <div class="agir"><SansDossier {c} {situation} {erreur} /></div>
  {/key}
{:else if situation === 'inconnu'}
  <div class="agir">
    {#if erreur}<PhraseErreur {erreur} />{/if}
    <p class="doux">
      {c.aTelecharger
        ? t('agir.lire_en_ligne_taille', { taille: taille(c.aTelecharger) })
        : t('agir.lire_en_ligne')}
    </p>
    <Bouton plein large principal desactive={!connecte} onclick={() => app.envois.comparer([c.id])}>
      {t('agir.verifier')}
    </Bouton>
  </div>
{:else if situation === 'choisir' && conseil}
  <div class="agir">
    {#if erreur}<PhraseErreur {erreur} />{/if}
    <SuivreLeConseil {c} {conseil} />
  </div>
{:else if situation === 'choisir'}
  <div class="agir">
    {#if erreur}<PhraseErreur {erreur} />{/if}
    <Choisir {c} {liste} />
  </div>
{:else if situation === 'telecharger'}
  <div class="agir">
    {#if erreur}<PhraseErreur {erreur} />{/if}
    <NoteEnLigne {c} />
    <Bouton
      plein
      large
      principal
      ecrit
      desactive={!connecte}
      suite={aTelecharger ? taille(aTelecharger) : null}
      onclick={() => app.envois.telecharger([c.id])}
    >
      {boutonDuTelechargement(liste.lue ? liste.autres : null, c.aRecuperer)}
    </Bouton>
  </div>
{:else if retrait && tache?.phase === 'echec'}
  <div class="agir"><RetraitRefuse id={c.id} erreur={retrait} /></div>
{:else if situation === 'publier'}
  <div class="agir"><Publier {c} {liste} {probleme} /></div>
{:else if erreur || (c.decoches && liste.cases)}
  <div class="agir">
    {#if retrait}<p>{t('agir.publie_malgre')}</p>{/if}
    {#if erreur}<PhraseErreur {erreur} />{/if}
    {#if retrait}<Remettre id={c.id} plein />{/if}
    {#if !erreur}
      <Bouton plein large principal desactive onclick={() => {}}>{t('agir.cocher')}</Bouton>
    {:else if tache && estDe('discord', erreur)}
      <Bouton large onclick={() => app.envois.renvoyerAnnonce(tache)}>
        {t('agir.renvoyer_annonce')}
      </Bouton>
    {:else if probleme.autreBouton}
      <Bouton large onclick={() => app.agir(erreur, c.id)}>{probleme.autreBouton}</Bouton>
    {/if}
  </div>
{/if}
