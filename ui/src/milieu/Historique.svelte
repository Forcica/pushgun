<script lang="ts">
  import Attente from '../composants/Attente.svelte'
  import ListeVirtuelle from '../composants/ListeVirtuelle.svelte'
  import { app } from '../lib/application.svelte'
  import { quiDure } from '../lib/attente'
  import type { Ligne } from '../lib/lignes'
  import { noteOuRien, signature, t } from '../lib/textes'

  let { c }: { c: Ligne } = $props()

  const vue = $derived(app.contents.vue(c.id))
  const versions = $derived(app.lectures.versions.get(c.id))
</script>

<div class="versions">
  {#if !versions}
    <div class="seul"><Attente texte={t('historique.lecture')} /></div>
  {:else if !versions.length}
    <p class="seul doux">{t('historique.aucune')}</p>
  {:else}
    <ListeVirtuelle
      elements={versions}
      cleDe={(v) => String(v.version)}
      hauteurDe={() => 60}
      nom={t('historique.versions')}
      nomLu={(v) =>
        t('historique.ligne', { note: noteOuRien(v), signature: signature(v, app.lecteur) })}
      choisi={String((versions.find((v) => v.version === vue.version) ?? versions[0]!).version)}
      onchoisir={(v) => (vue.version = v.version)}
    >
      {#snippet ligne(v, choisi)}
        <div class={['version', { choisi }]}>
          <div
            class={['coupe', 'note', { doux: !v.note }]}
            data-nom={(v.note && !v.horsOutil) || undefined}
          >
            {noteOuRien(v)}
          </div>
          <div class="doux petit coupe">{signature(v, app.lecteur)}</div>
        </div>
      {/snippet}
    </ListeVirtuelle>
  {/if}
</div>
<div class="pied">
  <button
    type="button"
    class="lien"
    onclick={quiDure(() => app.faire(app.moteur.ouvrirSauvegardes()))}
  >
    {t('historique.anciens')}
  </button>
</div>

<style>
  .versions {
    flex: 1;
    min-height: 0;
    padding-inline: 12px;
  }
  .seul {
    padding: 14px 12px;
  }
  .pied {
    flex: none;
    padding: 14px 24px 22px;
    box-shadow: 0 -16px 20px var(--milieu);
  }
  .version {
    display: grid;
    align-content: center;
    height: 58px;
    padding: 0 12px;
    border-radius: 9px;
    line-height: 18px;
  }
  .note {
    font-weight: 600;
  }
  .version:hover {
    background: var(--survol);
  }
  .version.choisi {
    background: var(--choisi);
  }
</style>
