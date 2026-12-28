<script lang="ts">
  import Attente from '../composants/Attente.svelte'
  import Bouton from '../composants/Bouton.svelte'
  import PhraseErreur from '../composants/PhraseErreur.svelte'
  import { app } from '../lib/application.svelte'
  import { t } from '../lib/textes'
  import type { Id, Niveau } from '../lib/types'
  import Boite from './Boite.svelte'

  const NIVEAUX: Niveau[] = ['arrete', 'regarder', 'demander', 'autoriser']
  const a = app.assistant

  const possibles = $derived(
    app.contents.lignes.filter(
      (c) => (!c.lien && c.dossier !== null && c.peutPublier) || a.contents.includes(c.id),
    ),
  )
  function cocher(id: Id, oui: boolean) {
    const autres = a.contents.filter((x) => x !== id)
    void a.regler({ contents: oui ? [...autres, id] : autres })
  }

  let copiee = $state(false)
  async function copier() {
    await app.fenetre.copier(await app.moteur.configurationAssistant())
    copiee = true
    setTimeout(() => (copiee = false), 2000)
  }
</script>

<Boite titre={t('assistant.titre')}>
  <p class="doux">{t('assistant.quoi')}</p>

  <fieldset>
    <legend>{t('assistant.droits')}</legend>
    {#each NIVEAUX as niveau (niveau)}
      <label>
        <input
          type="radio"
          name="niveau"
          value={niveau}
          checked={a.niveau === niveau}
          onchange={() => a.regler({ niveau })}
        />
        <span>
          <b>{t(`assistant.niveau.${niveau}.nom`)}</b>
          <span class="doux petit">{t(`assistant.niveau.${niveau}.aide`)}</span>
        </span>
      </label>
    {/each}
  </fieldset>
  {#if a.erreur}<PhraseErreur erreur={a.erreur} />{/if}
  {#if app.lecture && (a.niveau === 'demander' || a.niveau === 'autoriser')}
    <p>{t('assistant.mode_lecture')}</p>
  {/if}

  {#if a.niveau === 'autoriser'}
    <fieldset>
      <legend>{t('assistant.contents')}</legend>
      {#if possibles.length}
        <ul>
          {#each possibles as c (c.id)}
            <li>
              <label>
                <input
                  type="checkbox"
                  checked={a.contents.includes(c.id)}
                  onchange={(e) => cocher(c.id, e.currentTarget.checked)}
                />
                <span class="coupe" data-nom>{c.nom}</span>
              </label>
            </li>
          {/each}
        </ul>
        {#if !a.contents.length}<p>{t('assistant.aucun_coche')}</p>{/if}
      {:else}
        <p class="doux">{t('gauche.aucun')}</p>
      {/if}
    </fieldset>
    <p class="doux petit">{t('assistant.clic_garde')}</p>
  {/if}

  <div class="etiquette">
    <span class="titre-de-liste">{t('assistant.brancher')}</span>
    <ol class="doux">
      <li>{t('assistant.etape.copier')}</li>
      <li>{t('assistant.etape.coller')}</li>
      <li>{t('assistant.etape.relancer')}</li>
    </ol>
    <div>
      <Bouton onclick={() => app.faire(copier())}>
        {t(copiee ? 'assistant.copiee' : 'assistant.copier')}
      </Bouton>
    </div>
  </div>

  {#snippet bas()}
    {#if a.occupe}
      <div class="attente"><Attente texte={t('assistant.enregistrement')} /></div>
    {/if}
    <Bouton plein onclick={() => (app.boite = null)}>{t('commun.fermer')}</Bouton>
  {/snippet}
</Boite>

<style>
  fieldset {
    display: grid;
    gap: 2px;
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend,
  .titre-de-liste {
    padding: 0;
    margin-block-end: 6px;
    font-weight: 600;
  }
  label {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  fieldset > label {
    margin-inline: -10px;
    padding: 7px 10px;
    border-radius: 9px;
  }
  fieldset > label:hover {
    background: var(--survol);
  }
  fieldset > label > span {
    display: grid;
  }
  b {
    font-weight: 500;
  }
  ul {
    max-height: 196px;
    margin-block-end: 6px;
    padding: 5px;
    overflow: auto;
    border-radius: 9px;
    background: var(--haut);
  }
  li label {
    min-height: 32px;
    padding: 0 9px;
    border-radius: 6px;
  }
  ul label:hover {
    background: var(--survol);
  }
  ol {
    display: grid;
    gap: 3px;
    margin-block-end: 8px;
    padding-inline-start: 20px;
    list-style: decimal;
  }
  .attente {
    margin-inline-end: auto;
  }
</style>
