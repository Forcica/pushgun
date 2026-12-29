<script lang="ts">
  import Bouton from '../../composants/Bouton.svelte'
  import { app } from '../../lib/application.svelte'
  import { nomDuSalon } from '../../lib/salons'
  import { t } from '../../lib/textes'
  import type { Salon } from '../../lib/types'
  import CaseDeReglage from './CaseDeReglage.svelte'

  const { salons } = $derived(app.reglages)

  function pourQuoi({ contents }: Salon): string {
    if (contents) return t('discord.pour', { n: contents.length })
    return t(salons.length > 1 ? 'discord.pour_le_reste' : 'discord.pour_tout')
  }
</script>

<div class="etiquette">
  <span>{t('reglages.discord')}</span>
  {#if salons.length}
    <CaseDeReglage cle="discordActif">{t('reglages.discord_actif')}</CaseDeReglage>
    <ul>
      {#each salons as salon (salon.id)}
        {const nom = $derived(nomDuSalon(salon))}
        <li>
          <div>
            <p class="coupe" data-nom>{nom}</p>
            <p class="doux petit">{pourQuoi(salon)}</p>
          </div>
          <button
            type="button"
            class="lien"
            aria-label={t('discord.modifier_nom', { nom })}
            onclick={() => (app.boite = { nom: 'webhook', id: salon.id })}
          >
            {t('discord.modifier')}
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="doux petit">{t('discord.quoi')}</p>
  {/if}
  <div>
    <Bouton onclick={() => (app.boite = { nom: 'webhook', id: null })}>
      {t('discord.ajouter')}
    </Bouton>
  </div>
</div>

<style>
  ul {
    padding-block: 3px;
    border-radius: 9px;
    background: var(--haut);
  }
  li {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    padding: 6px 12px;
  }
  li > div {
    min-width: 0;
  }
  .lien {
    flex: none;
  }
</style>
