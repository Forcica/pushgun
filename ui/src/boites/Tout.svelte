<script lang="ts">
  import { untrack } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import Bouton from '../composants/Bouton.svelte'
  import VignetteDuContent from '../composants/VignetteDuContent.svelte'
  import { app } from '../lib/application.svelte'
  import { lisible } from '../lib/lisible'
  import { liste, phraseDEtat, t, toutFaire } from '../lib/textes'
  import type { Id } from '../lib/types'
  import Boite from './Boite.svelte'

  type Raison = 'choix' | 'nouveau' | 'droit' | 'suspens' | 'encours' | 'probleme'

  const lignes = untrack(() => app.contents.lancables)
  const laisses = new SvelteSet<Id>()
  let notes = $state<Record<Id, string>>({})
  for (const { c, action } of lignes)
    if (action === 'publier')
      app.lectures.noteDe(c.id).then(
        (note) => (notes[c.id] ??= note),
        () => {},
      )

  for (const { c, action } of lignes)
    if (action === 'telecharger' && !app.lectures.versions.has(c.id))
      void app.lectures.lireVersions(c.id)
  const noteEnLigne = (id: Id) =>
    lisible(app.lectures.versions.get(id)?.find((v) => v.enLigne)?.note ?? '')

  const partent = $derived(lignes.filter(({ c }) => !laisses.has(c.id)))
  const ids = (action: string) => partent.filter((l) => l.action === action).map(({ c }) => c.id)

  const RAISONS = {
    choisir: 'choix',
    nouveau: 'nouveau',
    publier: 'droit',
    suspens: 'suspens',
    encours: 'encours',
  } as const
  const restes = untrack(() => {
    const prises = new Set(lignes.map(({ c }) => c.id))
    const noms = new Map<Raison, string[]>()
    for (const c of app.contents.aTraiter) {
      if (prises.has(c.id)) continue
      const situation = app.contents.situation(c.id)
      const raison = situation in RAISONS ? RAISONS[situation as keyof typeof RAISONS] : 'probleme'
      noms.set(raison, [...(noms.get(raison) ?? []), c.nom])
    }
    return [...noms]
  })

  function lancer() {
    for (const id of ids('publier'))
      if (notes[id] !== undefined) app.lectures.notes.set(id, notes[id])
    void app.envois.publier(ids('publier'))
    void app.envois.telecharger(ids('telecharger'))
    void app.envois.comparer(ids('verifier'))
    app.boite = null
  }
</script>

{#snippet note()}
  {#each restes as [raison, noms] (raison)}
    <p>{t(`tout.reste.${raison}`, { n: noms.length, noms: liste(noms) })}</p>
  {/each}
{/snippet}

<Boite titre={toutFaire(lignes)} note={restes.length ? note : undefined}>
  <ul>
    {#each lignes as { c, action } (c.id)}
      {const pris = $derived(!laisses.has(c.id))}
      <li>
        <input
          type="checkbox"
          aria-label={c.nom}
          checked={pris}
          onchange={() => (pris ? laisses.add(c.id) : laisses.delete(c.id))}
        />
        <VignetteDuContent {c} />
        <div>
          <b class="coupe" data-nom>{c.nom}</b>
          {#if action === 'publier'}
            <input
              class="note doux petit"
              maxlength="500"
              aria-label={t('tout.note_pour', { nom: c.nom })}
              placeholder={t('agir.note_vide')}
              disabled={!pris}
              bind:value={() => notes[c.id] ?? '', (texte) => (notes[c.id] = texte)}
            />
          {:else if action === 'telecharger' && noteEnLigne(c.id)}
            <p class="doux petit coupe" data-nom>{noteEnLigne(c.id)}</p>
          {:else}
            <p class="doux petit">
              {phraseDEtat(c, app.contents.situation(c.id), {
                tache: undefined,
                fini: undefined,
                aChoisir: [],
                lecteur: app.lecteur,
              })}
            </p>
          {/if}
        </div>
        <span class="doux petit">{t(`tout.${action}`)}</span>
      </li>
    {/each}
  </ul>
  {#snippet bas()}
    <Bouton onclick={() => (app.boite = null)}>{t('commun.annuler')}</Bouton>
    <Bouton plein ecrit desactive={!partent.length || !app.steam.connecte} onclick={lancer}>
      {t('tout.lancer')}
    </Bouton>
  {/snippet}
</Boite>

<style>
  ul {
    display: grid;
    gap: 14px;
  }
  li {
    display: grid;
    grid-template-columns: auto 40px minmax(0, 1fr) auto;
    gap: 12px;
    align-items: center;
  }
  b {
    display: block;
    font-weight: 600;
    line-height: 19px;
  }
  .note {
    display: block;
    width: calc(100% + 16px);
    height: 22px;
    margin-inline: -8px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: none;
    text-overflow: ellipsis;
    user-select: text;
  }
  .note:hover:not(:disabled) {
    background: var(--survol);
  }
  .note:focus {
    outline: 2px solid var(--focus);
    outline-offset: 0;
    background: var(--haut);
    color: var(--texte);
  }
</style>
