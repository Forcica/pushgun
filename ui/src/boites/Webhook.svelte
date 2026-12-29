<script lang="ts">
  import { untrack } from 'svelte'
  import Bouton from '../composants/Bouton.svelte'
  import PhraseErreur from '../composants/PhraseErreur.svelte'
  import { app } from '../lib/application.svelte'
  import { quiDure } from '../lib/attente'
  import { Essai } from '../lib/essai.svelte'
  import { nomDuSalon } from '../lib/salons'
  import { t } from '../lib/textes'
  import type { Id } from '../lib/types'
  import Boite from './Boite.svelte'

  let { id }: { id: string | null } = $props()

  const avant = untrack(() => app.reglages.salons.find((s) => s.id === id) ?? null)
  const essai = new Essai()
  let nom = $state(avant?.nom ?? '')
  let url = $state('')
  let certains = $state(avant ? avant.contents !== null : app.reglages.salons.length > 0)
  let contents = $state.raw<Id[]>(avant?.contents ?? [])
  let contributeurs = $state(avant?.contributeurs ?? false)
  let essaiParti = $state(false)

  const possibles = $derived(
    app.contents.lignes.filter((c) => (!c.lien && c.dossier !== null) || contents.includes(c.id)),
  )
  const incomplet = $derived((!avant && !url.trim()) || (certains && !contents.length))

  function ailleurs(content: Id): string | null {
    const salon = app.reglages.salons.find((s) => s.id !== id && s.contents?.includes(content))
    return salon ? nomDuSalon(salon) : null
  }
  function cocher(content: Id, oui: boolean) {
    const autres = contents.filter((x) => x !== content)
    contents = oui ? [...autres, content] : autres
  }
  function revenir() {
    if (app.boite?.nom === 'webhook') app.boite = { nom: 'reglages' }
  }

  const enregistrer = () =>
    essai.faire(async () => {
      await app.moteur.enregistrerSalon({
        id,
        nom: nom.trim(),
        url: url.trim() || null,
        contents: certains ? contents : null,
        contributeurs,
      })
      if (!avant && !app.reglages.discordActif) await app.ecrireReglages({ discordActif: true })
      await app.relireReglages()
      revenir()
    })
  const retirer = () =>
    essai.faire(async () => {
      await app.moteur.retirerSalon(avant!.id)
      await app.relireReglages()
      revenir()
    })
  const essayer = () =>
    essai.faire(async () => {
      essaiParti = false
      await app.moteur.testerSalon(avant!.id)
      essaiParti = true
    })
</script>

<Boite titre={t(avant ? 'discord.titre' : 'discord.titre_neuf')}>
  <label class="etiquette">
    {t('discord.nom')}
    <input
      class="champ"
      maxlength="40"
      spellcheck="false"
      placeholder={t('discord.nom_vide')}
      bind:value={nom}
    />
  </label>

  <div class="etiquette">
    <label for="webhook">{t('discord.adresse')}</label>
    <input
      id="webhook"
      class="champ"
      type="url"
      autocomplete="off"
      spellcheck="false"
      placeholder={t(avant ? 'discord.adresse_gardee' : 'discord.adresse_vide')}
      bind:value={url}
    />
    {#if avant}<p class="doux petit">{t('discord.adresse_changer')}</p>{/if}
    <div class="rang">
      {#if avant}
        <Bouton onclick={essayer}>{t(essaiParti ? 'discord.essai_parti' : 'discord.essai')}</Bouton>
      {/if}
      <button
        type="button"
        class="lien petit"
        onclick={quiDure(() => app.faire(app.moteur.ouvrirAideDiscord()))}
      >
        {t('discord.aide')}
      </button>
    </div>
  </div>

  <fieldset>
    <legend>{t('discord.contents')}</legend>
    <label>
      <input type="radio" name="contents" value={false} bind:group={certains} />
      {t('discord.tous')}
    </label>
    <label>
      <input type="radio" name="contents" value={true} bind:group={certains} />
      {t('discord.certains')}
    </label>
    {#if certains}
      {#if possibles.length}
        <ul>
          {#each possibles as c (c.id)}
            {const autre = $derived(ailleurs(c.id))}
            <li>
              <label>
                <input
                  type="checkbox"
                  checked={contents.includes(c.id)}
                  onchange={(e) => cocher(c.id, e.currentTarget.checked)}
                />
                <span class="coupe" data-nom>{c.nom}</span>
                {#if autre}<span class="doux petit coupe">{t('discord.deja', { nom: autre })}</span>{/if}
              </label>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="doux">{t('gauche.aucun')}</p>
      {/if}
    {/if}
  </fieldset>

  <div class="etiquette">
    <label class="case">
      <input type="checkbox" bind:checked={contributeurs} />
      {t('discord.contributeurs')}
    </label>
    {#if contributeurs}
      <p class="doux petit">{t('discord.contributeurs_aide')}</p>
      <p class="doux petit">{t('discord.contributeurs_retires')}</p>
    {/if}
  </div>
  {#if essai.erreur}<PhraseErreur erreur={essai.erreur} />{/if}

  {#snippet bas()}
    {#if avant}
      <div class="gauche"><Bouton onclick={retirer}>{t('discord.retirer')}</Bouton></div>
    {/if}
    <Bouton onclick={revenir}>{t('commun.annuler')}</Bouton>
    <Bouton plein desactive={incomplet} onclick={enregistrer}>{t('discord.enregistrer')}</Bouton>
  {/snippet}
</Boite>

<style>
  fieldset {
    display: grid;
    gap: 2px;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    padding: 0;
    margin-block-end: 6px;
  }
  fieldset label,
  .case {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  fieldset > label {
    margin-inline: -10px;
    padding: 5px 10px;
    border-radius: 9px;
  }
  fieldset > label:hover,
  ul label:hover {
    background: var(--survol);
  }
  ul {
    max-height: 196px;
    margin-block-start: 6px;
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
  li .petit {
    flex: none;
    max-width: 45%;
    margin-inline-start: auto;
  }
  .rang {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .gauche {
    margin-inline-end: auto;
  }
</style>
