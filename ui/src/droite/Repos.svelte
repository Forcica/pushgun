<script lang="ts">
  import Bouton from '../composants/Bouton.svelte'
  import { app } from '../lib/application.svelte'
  import type { Ligne } from '../lib/lignes'
  import { quand, t } from '../lib/textes'
  import Panneau from './Panneau.svelte'

  let { c }: { c: Ligne } = $props()

  const fini = $derived(app.taches.fini(c.id))
  const titre = $derived.by(() => {
    if (fini?.sens === 'recuperer') return t('repos.telecharge')
    if (!fini?.fichiers) return t('repos.aucun_changement')
    return t(fini.retires ? 'repos.publies_avec_retraits' : 'repos.publies', { n: fini.fichiers })
  })
  const texte = $derived.by(() => {
    if (c.decoches) return t('repos.decoches', { n: c.decoches })
    if (c.etat === 'a_jour' && c.baseVersion !== null) return t('repos.identique')
    if (c.etat === 'verification') return t('etat.a_jour_avant')
    return fini ? t('etat.publie', { date: quand(fini.le, app.maintenant) }) : null
  })
</script>

<Panneau {titre} {texte}>
  {#if fini?.remplaces}
    <li>
      <span>{t('agir.anciens_gardes', { jours: app.reglages.joursSauvegarde })}</span>
      <Bouton onclick={() => app.faire(app.moteur.ouvrirSauvegardes())}>
        {t('agir.voir_anciens')}
      </Bouton>
    </li>
  {/if}
  <li>
    <span>{t('repos.modifier')}</span>
    <Bouton onclick={() => app.faire(app.moteur.ouvrirDossier(c.id))}>
      {t('repos.ouvrir_dossier')}
    </Bouton>
  </li>
  <li>
    <span>{t('repos.voir_page')}</span>
    <Bouton onclick={() => app.faire(app.moteur.ouvrirPage(c.id))}>
      {t('repos.ouvrir_steam')}
    </Bouton>
  </li>
</Panneau>
