<script lang="ts">
  import type { Ligne } from '../lib/lignes'
  import { cheminLisible } from '../lib/lisible'
  import { liste as enumerer, t, taille } from '../lib/textes'
  import type { LienPropose } from '../lib/types'
  import Panneau from './Panneau.svelte'

  let { c, lien }: { c: Ligne; lien: LienPropose } = $props()

  const { types } = $derived(lien)
</script>

<Panneau titre={t('nouveau.titre')} texte={t('nouveau.texte')}>
  <li>
    <span>{t('nouveau.dossier')}</span>
    <span class="doux chemin" data-nom>{cheminLisible(c.dossier ?? '')}</span>
  </li>
  {#if types.length}
    <li>
      <span>{t('nouveau.contenu')}</span>
      <span class="doux">
        {enumerer(types.map((x) => t(`types.nombre.${x.type}`, { n: x.nombre })))}
      </span>
    </li>
  {/if}
  <li><span>{t('page.taille')}</span><span class="doux">{taille(c.taille)}</span></li>
</Panneau>

<style>
  .chemin {
    overflow-wrap: anywhere;
  }
</style>
