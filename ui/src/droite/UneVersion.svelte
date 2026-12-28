<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import { app } from '../lib/application.svelte'
  import type { Ligne } from '../lib/lignes'
  import { nombre, noteOuRien, signature, t } from '../lib/textes'
  import type { Version } from '../lib/types'
  import Panneau from './Panneau.svelte'

  let { c, version }: { c: Ligne; version: Version } = $props()

  const comptes = $derived([
    ['historique.numero', version.version],
    ['historique.ajoutes', version.ajoutes],
    ['historique.modifies', version.modifies],
    ['historique.supprimes', version.supprimes],
  ] as const)
</script>

<Panneau
  titre={noteOuRien(version)}
  nom={Boolean(version.note) && !version.horsOutil}
  texte={signature(version, app.lecteur)}
>
  {#if !version.horsOutil}
    {#each comptes as [cle, n] (cle)}
      <li><span>{t(cle)}</span><span class="doux">{nombre(n)}</span></li>
    {/each}
  {/if}
  <li>
    <span>{t('historique.sur_steam')}</span>
    <Bouton onclick={() => app.faire(app.moteur.ouvrirHistoriqueSteam(c.id))}>
      {t('repos.ouvrir_steam')}
    </Bouton>
  </li>
</Panneau>
