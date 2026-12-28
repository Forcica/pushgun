<script module lang="ts">
  let enCours: HTMLAudioElement | null = null
</script>

<script lang="ts">
  import Icone from '../composants/Icone.svelte'
  import { nombre, t } from '../lib/textes'
  import type { Apercu } from '../lib/types'

  interface Props {
    apercu: Apercu
    titre: string
    detail?: string
    haute?: boolean
  }
  let { apercu, titre, detail, haute = false }: Props = $props()

  let audio = $state<HTMLAudioElement>()
  let pause = $state(true)
  let temps = $state(0)
  let duree = $state(0)

  const longueur = $derived(apercu.duree ?? (Number.isFinite(duree) ? duree : 0))
  const infos = $derived(
    apercu.format && apercu.frequence
      ? t('apercu.son', { format: apercu.format, frequence: nombre(apercu.frequence) })
      : null,
  )
  const secondes = (n: number) => t('apercu.duree', { n: nombre(n, 1) })

  function basculer() {
    if (!audio) return
    if (!pause) return audio.pause()
    if (enCours !== audio) enCours?.pause()
    enCours = audio
    void audio.play()
  }
  $effect(() => {
    const lecteur = audio
    return () => lecteur?.pause()
  })
</script>

<section>
  <p class="titre-du-son">
    <b>{titre}</b>{#if detail}<span class="doux">{detail}</span>{/if}
  </p>
  <div class={['son', { haute }]}>
    {#if apercu.url}
      <audio
        bind:this={audio}
        bind:paused={pause}
        bind:currentTime={temps}
        bind:duration={duree}
        onended={() => (temps = 0)}
        src={apercu.url}
      ></audio>
      <button
        type="button"
        aria-label={t(pause ? 'apercu.ecouter' : 'apercu.arreter')}
        onclick={basculer}
      >
        <Icone nom={pause ? 'ecouter' : 'pause'} taille={20} trait={1.8} />
      </button>
    {/if}
    {#if apercu.onde}
      {const onde = $derived(apercu.onde)}
      <span class="onde" aria-hidden="true">
        {#each onde as hauteur, i (i)}
          <i
            class={{ lu: longueur > 0 && i / onde.length < temps / longueur }}
            style:height="{Math.max(3, hauteur * 100)}%"
          ></i>
        {/each}
      </span>
    {/if}
  </div>
  <p class="doux petit temps">
    {#if longueur}
      <span>{t('apercu.position', { temps: secondes(temps), duree: secondes(longueur) })}</span>
    {/if}
    {#if infos}<span>{infos}</span>{/if}
  </p>
</section>

<style>
  section {
    width: min(620px, 100%);
    margin-inline: auto;
  }
  .titre-du-son {
    display: flex;
    flex-wrap: wrap;
    gap: 0 10px;
    margin-block-end: 14px;
  }
  .son {
    display: flex;
    gap: 22px;
    align-items: center;
    height: 96px;
  }
  .haute {
    height: 180px;
  }
  button {
    display: grid;
    flex: none;
    place-items: center;
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: var(--texte);
    color: var(--encre);
  }
  button:hover {
    background: #fff;
  }
  .onde {
    display: flex;
    flex: 1;
    gap: 3px;
    align-items: center;
    height: 100%;
  }
  i {
    flex: 1;
    border-radius: 2px;
    background: #4b4e57;
  }
  .lu {
    background: var(--texte);
  }
  .temps {
    display: flex;
    flex-wrap: wrap;
    gap: 0 16px;
    justify-content: space-between;
    margin-block-start: 14px;
    padding-inline-start: 78px;
    font-variant-numeric: tabular-nums;
  }
</style>
