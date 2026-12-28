<script lang="ts">
  import Attente from '../../composants/Attente.svelte'
  import PhraseErreur from '../../composants/PhraseErreur.svelte'
  import { app } from '../../lib/application.svelte'
  import type { Ligne } from '../../lib/lignes'
  import { estActive } from '../../lib/taches'
  import { t } from '../../lib/textes'
  import Agir from './Agir.svelte'
  import Collection from './Collection.svelte'
  import Demande from './Demande.svelte'
  import Liste from './Liste.svelte'

  let { c }: { c: Ligne } = $props()

  const recherche = $derived(app.doublons.de(c.id))
  const resultat = $derived(recherche.resultat)
  const derniere = $derived(app.taches.rechercheDe(c.id))
  const tache = $derived(derniere && estActive(derniere) ? derniere : null)
  const erreur = $derived(
    recherche.erreur ?? (derniere?.phase === 'echec' ? derniere.erreur : null),
  )
</script>

{#if !resultat}
  <div class="seul">
    {#if erreur}<PhraseErreur {erreur} />{:else}<Attente texte={t('milieu.lecture')} />{/if}
  </div>
{:else}
  {#if recherche.demande}
    <Demande {recherche} />
  {:else if resultat.collection}
    <Collection
      {c}
      {recherche}
      {resultat}
      titre={resultat.collection.titre}
      active={tache !== null}
    />
    <Liste {c} {recherche} aucunParmi={tache ? 0 : resultat.compares} />
  {/if}
  <Agir {c} {recherche} {resultat} {tache} {erreur} />
{/if}

<style>
  .seul {
    padding: 14px 12px;
  }
</style>
