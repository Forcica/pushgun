<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import type { Ligne } from '../../lib/lignes'
  import { lisible } from '../../lib/lisible'
  import type { ListeDuContent } from '../../lib/liste.svelte'
  import type { Probleme } from '../../lib/probleme.svelte'
  import { t, taille } from '../../lib/textes'
  import AnciensGardes from './AnciensGardes.svelte'
  import AnnoncePrevue from './AnnoncePrevue.svelte'
  import Remettre from './Remettre.svelte'

  let { c, liste, probleme }: { c: Ligne; liste: ListeDuContent; probleme: Probleme } = $props()

  const { erreur, retrait } = $derived(probleme)
  const vue = $derived(app.contents.vue(c.id))
  const doublons = $derived(app.doublons.de(c.id))
  const rapport = $derived(app.lectures.rapports.get(c.id))
  const n = $derived(liste.lue ? liste.coches : c.aPublier)
  const rienDeCoche = $derived(liste.lue && liste.coches === 0)

  const poids = $derived.by(() => {
    if (!rapport) return c.taille
    return app.reglages.exclureInutiles ? rapport.tailleSansInutiles : rapport.taille
  })
  const tropGros = $derived(poids > app.limite)

  const signales = $derived.by(() => {
    const genres = liste.changements
      .filter((x) => x.genre !== 'supprime')
      .map((x) => doublons.signales.get(x.chemin)?.genre)
    const compter = (genre: string) => genres.filter((g) => g === genre).length
    return [
      ['agir.deja_ailleurs', compter('identique')],
      ['agir.meme_nom', compter('different')],
    ] as const
  })

  const note = {
    get texte() {
      const proposee = app.lectures.listes.get(c.id)?.noteProposee ?? ''
      return app.lectures.notes.get(c.id) ?? lisible(proposee)
    },
    set texte(texte: string) {
      app.lectures.notes.set(c.id, texte)
    },
  }
  function laisserEnLigne() {
    const chemins = liste.suppressions.map((x) => x.chemin)
    app.lectures.cocher(c.id, chemins, false)
  }
</script>

{#if retrait}<p>{t('agir.publie_malgre')}</p>{/if}
{#if erreur}<PhraseErreur {erreur} />{/if}
{#if retrait}<Remettre id={c.id} />{/if}
{#if doublons.aRepublier}<p role="status">{t('agir.a_republier')}</p>{/if}
{#if app.contents.resteLEtapeDeux.has(c.id)}
  <div>
    <p>{t('choix.etape_2')}</p>
    {#if app.taches.fini(c.id)?.remplaces}<div class="doux"><AnciensGardes /></div>{/if}
  </div>
{/if}
{#if tropGros}
  <p role="alert">
    {t('agir.trop_gros', {
      taille: taille(poids),
      limite: taille(app.limite),
      excedent: taille(poids - app.limite),
    })}
  </p>
{/if}
{#each ['interdits', 'horsListe'] as const as remarque (remarque)}
  {const n = $derived(rapport?.[remarque]?.length ?? 0)}
  {#if n}
    <p class="doux">
      {t(remarque === 'interdits' ? 'agir.interdits' : 'agir.hors_liste', { n })}
      <button type="button" class="lien" onclick={() => (vue.remarque = remarque)}>
        {t('agir.voir')}
      </button>
    </p>
  {/if}
{/each}
{#each signales as [cle, n] (cle)}
  {#if n}
    <p class="doux">
      {t(cle, { n })}
      <button type="button" class="lien" onclick={() => (vue.onglet = 'doublons')}>
        {t('agir.voir_doublons', { n })}
      </button>
    </p>
  {/if}
{/each}
{#if liste.suppressions.length}
  {const n = $derived(liste.suppressions.length)}
  {const exclus = $derived(liste.suppressions.some((x) => x.exclu))}
  <p class="doux">
    {t(exclus ? 'agir.plus_publies' : 'agir.plus_dans_dossier', { n })}
    <button type="button" class="lien" onclick={laisserEnLigne}>
      {t('agir.laisser_en_ligne', { n })}
    </button>
  </p>
{/if}
{#if c.peutPublier}
  <textarea
    class="champ"
    bind:value={note.texte}
    maxlength="500"
    aria-label={t('agir.note')}
    placeholder={t('agir.note_vide')}></textarea>
  <AnnoncePrevue {c} />
  <Bouton
    plein
    large
    principal
    ecrit
    suite={liste.lue && liste.poids ? taille(liste.poids) : null}
    desactive={!liste.lue || rienDeCoche || tropGros || !app.steam.connecte}
    onclick={() => app.envois.publier([c.id])}
  >
    {rienDeCoche ? t('agir.cocher') : t('agir.publier', { n })}
  </Bouton>
{:else if !erreur}
  <p class="doux">{t('agir.pas_ton_content')}</p>
{/if}

<style>
  textarea {
    height: 66px;
  }
</style>
