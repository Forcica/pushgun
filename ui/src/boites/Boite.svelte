<script lang="ts">
  import type { Snippet } from 'svelte'
  import { app } from '../lib/application.svelte'
  import { cacherInfobulle } from '../lib/infobulle'
  import { t } from '../lib/textes'
  import { titre as classe } from '../lib/titre'

  interface Props {
    titre: string
    children: Snippet
    note?: Snippet
    bas: Snippet
  }
  let { titre, children, note, bas }: Props = $props()

  const uid = $props.id()
  let boite: HTMLDialogElement
  $effect(() => {
    cacherInfobulle()
    boite.showModal()
  })
</script>

<dialog bind:this={boite} aria-labelledby={uid} onclose={() => (app.boite = null)}>
  <h2 id={uid} class={classe(titre)}>{titre}</h2>
  <div class="corps">{@render children()}</div>
  {#if note}<div class="note doux petit">{@render note()}</div>{/if}
  {#if app.assistant.attend}
    <div class="note petit" role="status">{t('assistant.derriere')}</div>
  {/if}
  <div class="bas">{@render bas()}</div>
</dialog>

<style>
  dialog {
    width: min(500px, calc(100vw - 24px));
    max-height: calc(100vh - 24px);
    padding: 0;
    overflow: hidden;
    border: 0;
    border-radius: 14px;
    background: var(--milieu);
    box-shadow: 0 24px 70px #000c;
    color: var(--texte);
  }
  dialog[open] {
    display: flex;
    flex-direction: column;
  }
  dialog::backdrop {
    background: #000a;
  }
  h2 {
    flex: none;
    padding: 24px 24px 12px;
    font-size: 20px;
  }
  .corps {
    display: grid;
    flex: 1 1 auto;
    gap: 18px;
    align-content: start;
    min-height: 0;
    padding: 6px 24px 16px;
    overflow: auto;
  }
  .note {
    flex: none;
    max-height: 30vh;
    padding: 8px 24px;
    overflow: auto;
  }
  .bas {
    display: flex;
    flex: none;
    gap: 10px;
    align-items: center;
    justify-content: flex-end;
    padding: 12px 24px 24px;
    box-shadow: 0 -12px 16px var(--milieu);
  }
</style>
