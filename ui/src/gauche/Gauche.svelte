<script lang="ts">
  import ListeVirtuelle from '../composants/ListeVirtuelle.svelte'
  import MenuTri from '../composants/MenuTri.svelte'
  import { app } from '../lib/application.svelte'
  import { GROUPES, REPLIABLES, type Groupe, type Repliable } from '../lib/etat'
  import { sansAccent, type Ligne } from '../lib/lignes'
  import { choixVoulu } from '../lib/retenue.svelte'
  import { t } from '../lib/textes'
  import Entete from './Entete.svelte'
  import LigneDeContent from './LigneDeContent.svelte'
  import Pied from './Pied.svelte'
  import Pli, { PILE } from './Pli.svelte'
  import { etatLu } from './signe'

  let { champ = $bindable() }: { champ?: HTMLInputElement } = $props()

  type Rang =
    | { sorte: 'titre'; cle: string; groupe: Groupe }
    | { sorte: 'pli'; cle: string; groupe: Repliable; contents: Ligne[] }
    | { sorte: 'content'; cle: string; groupe: Groupe; c: Ligne }
  const HAUTEURS = { titre: 44, pli: 58, content: 58 }

  const cherche = $derived(sansAccent(app.contents.recherche))
  const seRepli = (groupe: Groupe): groupe is Repliable =>
    (REPLIABLES as readonly Groupe[]).includes(groupe)
  const rangs = $derived.by((): Rang[] => {
    const vus = GROUPES.map((groupe) => {
      const tous = app.contents.groupes[groupe]
      return { groupe, contents: cherche ? tous.filter((c) => c.cherche.includes(cherche)) : tous }
    }).filter(({ contents }) => contents.length)
    return vus.flatMap(({ groupe, contents }, i): Rang[] => {
      const lignes = contents.map((c): Rang => ({ sorte: 'content', cle: c.id, groupe, c }))
      if (i === 0) return lignes
      if (cherche || !seRepli(groupe)) return [{ sorte: 'titre', cle: groupe, groupe }, ...lignes]
      const pli: Rang = { sorte: 'pli', cle: groupe, groupe, contents }
      return app.contents.estOuvert(groupe)
        ? [pli, ...lignes]
        : [pli, ...lignes.filter((l) => l.cle === app.contents.courant?.id)]
    })
  })
  let enHaut = $state<Groupe | null>(null)
  const premier = $derived(rangs.some((r) => r.groupe === enHaut) ? enHaut : rangs[0]?.groupe)

  function nomLu(r: Rang): string {
    switch (r.sorte) {
      case 'titre':
        return t(`groupe.${r.groupe}`)
      case 'pli':
        return t(`groupe.pli.${r.groupe}`, { n: r.contents.length })
      case 'content':
        return r.c.debut
          ? t('gauche.ligne_debut', { nom: r.c.nom, debut: r.c.debut, etat: etatLu(r.c) })
          : t('gauche.ligne', { nom: r.c.nom, etat: etatLu(r.c) })
    }
  }
  function choisir(r: Rang, source: 'souris' | 'fleche' | 'entree') {
    if (r.sorte === 'content') {
      if (r.cle !== app.contents.courant?.id) choixVoulu()
      app.contents.choisir(r.cle)
    } else if (r.sorte === 'pli' && source !== 'fleche') app.contents.basculer(r.groupe)
  }
  function demander(vus: Rang[]) {
    const ici = vus.flatMap((r) =>
      r.sorte === 'content'
        ? [r.c]
        : r.sorte === 'pli' && r.groupe === 'jour'
          ? r.contents.slice(0, PILE)
          : [],
    )
    app.contents.demanderImages(
      ici.filter((c) => !c.image && !c.lien && !c.vignettes.length).map((c) => c.id),
    )
  }
</script>

<nav class="gauche" aria-label={t('gauche.titre')}>
  <Entete bind:champ />

  {#if rangs.length && premier}
    <div class="premier">
      <h2>{t(`groupe.${premier}`)}</h2>
      <MenuTri
        tris={app.contents.tris}
        tri={app.contents.tri}
        onchoisir={(tri) => app.contents.trier(tri)}
      />
    </div>
  {/if}
  <div class="liste">
    {#if rangs.length}
      <ListeVirtuelle
        elements={rangs}
        cleDe={(r) => r.cle}
        hauteurDe={(r) => HAUTEURS[r.sorte]}
        nom={t('gauche.titre')}
        {nomLu}
        choisi={app.contents.courant?.id ?? null}
        atteignable={(r) => r.sorte !== 'titre'}
        onchoisir={choisir}
        onvisibles={demander}
        onhaut={(r) => (enHaut = r.groupe)}
      >
        {#snippet ligne(r: Rang, choisi: boolean)}
          {#if r.sorte === 'titre'}
            <h2 class="titre-de-groupe">{t(`groupe.${r.groupe}`)}</h2>
          {:else if r.sorte === 'pli'}
            <Pli groupe={r.groupe} contents={r.contents} />
          {:else}
            <LigneDeContent c={r.c} groupe={r.groupe} {choisi} />
          {/if}
        {/snippet}
      </ListeVirtuelle>
    {:else}
      <p class="aucun doux">
        {app.contents.lignes.length ? t('gauche.rien_trouve') : t('gauche.aucun')}
      </p>
    {/if}
  </div>

  <Pied />
</nav>

<style>
  .gauche {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding-block-start: 10px;
  }
  .premier,
  .titre-de-groupe {
    color: var(--doux);
    font-size: 12.5px;
    font-weight: 600;
    line-height: 17px;
  }
  .premier {
    display: flex;
    flex: none;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
    padding: 11px 12px 5px 18px;
  }
  .titre-de-groupe {
    padding: 20px 8px 0;
  }
  .liste {
    flex: 1;
    min-height: 0;
    padding-inline: 10px;
  }
  .aucun {
    padding: 14px 8px;
  }
</style>
