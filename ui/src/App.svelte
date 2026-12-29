<script lang="ts">
  import { onMount } from 'svelte'
  import Accord from './boites/accord/Accord.svelte'
  import Ajouter from './boites/Ajouter.svelte'
  import Assistant from './boites/Assistant.svelte'
  import Nouveautes from './boites/Nouveautes.svelte'
  import Prendre from './boites/Prendre.svelte'
  import Quel from './boites/Quel.svelte'
  import Quitter from './boites/Quitter.svelte'
  import Reglages from './boites/reglages/Reglages.svelte'
  import Tout from './boites/Tout.svelte'
  import Webhook from './boites/Webhook.svelte'
  import Droite from './droite/Droite.svelte'
  import Gauche from './gauche/Gauche.svelte'
  import Bandes from './haut/Bandes.svelte'
  import BarreTitre from './haut/BarreTitre.svelte'
  import { app } from './lib/application.svelte'
  import { garderLeFocus } from './lib/focus'
  import { cacherInfobulle } from './lib/infobulle'
  import { ListeDuContent } from './lib/liste.svelte'
  import { suivreLeContent } from './lib/suivi.svelte'
  import Milieu from './milieu/Milieu.svelte'
  import Premier from './milieu/Premier.svelte'

  const c = $derived(app.contents.courant)
  const liste = new ListeDuContent(() => app.contents.courant)
  suivreLeContent()
  $effect(() => {
    if (c) app.contents.choisir(c.id)
  })

  let recherche = $state<HTMLInputElement>()

  function touche(evenement: KeyboardEvent) {
    const { key, ctrlKey, shiftKey, altKey } = evenement
    if (key === 'Escape') return cacherInfobulle()
    if (app.boite || app.accord || altKey || shiftKey) return
    if (key === 'F5') void app.verification.lancer()
    else if (ctrlKey && key.toLowerCase() === 'f') {
      recherche?.focus()
      recherche?.select()
    } else if (ctrlKey && key === 'Enter' && !evenement.repeat)
      document.querySelector<HTMLButtonElement>('[data-principal]')?.click()
    else return
    evenement.preventDefault()
  }

  onMount(garderLeFocus)
</script>

<svelte:window onkeydown={touche} />
<svelte:head><title>{app.nom}</title></svelte:head>

<div class="application">
  <BarreTitre />
  <Bandes />
  <main>
    <Gauche bind:champ={recherche} />
    {#if c}
      {#key c.id}
        <Milieu {c} {liste} />
        <Droite {c} {liste} />
      {/key}
    {:else}
      <Premier />
    {/if}
  </main>
</div>

{#if app.accord}
  {#key app.accord.cle}<Accord demande={app.accord} />{/key}
{/if}
{#if app.boite}
  {#key app.boite}
    {#if app.boite.nom === 'ajouter'}
      <Ajouter dossier={app.boite.dossier} />
    {:else if app.boite.nom === 'prendre'}
      <Prendre />
    {:else if app.boite.nom === 'quel'}
      <Quel dossier={app.boite.dossier} ancien={app.boite.ancien} />
    {:else if app.boite.nom === 'tout'}
      <Tout />
    {:else if app.boite.nom === 'reglages'}
      <Reglages />
    {:else if app.boite.nom === 'nouveautes'}
      <Nouveautes version={app.boite.version} notes={app.boite.notes} />
    {:else if app.boite.nom === 'assistant'}
      <Assistant />
    {:else if app.boite.nom === 'webhook'}
      <Webhook id={app.boite.id} />
    {:else}
      <Quitter />
    {/if}
  {/key}
{/if}

<style>
  .application {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
  }
  main {
    display: grid;
    flex: 1;
    grid-template: minmax(0, 1fr) / clamp(236px, 20vw, 320px) clamp(356px, 28.6vw, 460px) minmax(
        0,
        1fr
      );
    min-height: 0;
  }
</style>
