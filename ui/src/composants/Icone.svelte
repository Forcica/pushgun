<script module lang="ts">
  const DESSINS = {
    haut: 'M8 13V3M4 7l4-4 4 4',
    bas: 'M8 3v10M4 9l4 4 4-4',
    plus: 'M8 3v10M3 8h10',
    relire: 'M13 8a5 5 0 1 1-1.5-3.6M13 2.5v3h-3',
    chercher: 'M11.5 7a4.5 4.5 0 1 1-9 0 4.5 4.5 0 0 1 9 0zM10.5 10.5L14 14',
    dossier: 'M2 12.5v-9h4l1.5 2H14v7z',
    page: 'M9 3h4v4M13 3L7.5 8.5M6.5 4H3v9h9V9.5',
    alerte: 'M8 2.5l6 11H2zM8 6.5v3.2M8 11.6v.1',
    question: 'M5.7 5.9a2.3 2.3 0 1 1 3.4 2c-.8.5-1.1.9-1.1 1.7M8 12.3v.1',
    echec: 'M8 2a6 6 0 1 1 0 12A6 6 0 0 1 8 2zM8 5v3.6M8 11v.1',
    double: 'M6 6h7v7H6zM10 3.5V3H3v7h.5',
    oui: 'M3.5 8.5l3 3 6-7',
    reglages:
      'M2.5 5h6M12 5h1.5M2.5 11H4M7.5 11h6M11.9 5a1.7 1.7 0 1 1-3.4 0 1.7 1.7 0 0 1 3.4 0zM7.5 11a1.7 1.7 0 1 1-3.4 0 1.7 1.7 0 0 1 3.4 0z',
    croix: 'M3.5 3.5l9 9M12.5 3.5l-9 9',
    chevron: 'M4 6l4 4 4-4',
    glisser: 'M5 4L1.5 8 5 12M11 4l3.5 4L11 12',
    attente: 'M8 2.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zM8 5v3.2l2 1.3',
    ecouter: 'M5 3l8 5-8 5z',
    pause: 'M5 3v10M11 3v10',
    texture: 'M2.5 3h11v10h-11zM2.5 11l3.5-3.5 3 3 1.8-1.8 2.7 2.7M10.3 6v.1',
    materiau: 'M3 4h10M3 8h10M3 12h6',
    modele: 'M8 1.8l5.5 3v6.4L8 14.2l-5.5-3V4.8zM2.7 5L8 8l5.3-3M8 8v6',
    son: 'M2.5 6v4M5.3 3.5v9M8 5.5v5M10.7 2.5v11M13.5 6v4',
    map: 'M2.5 4.5L6 3l4 1.5L13.5 3v8.5L10 13l-4-1.5L2.5 13zM6 3v8.5M10 4.5V13',
    particules:
      'M8 2v3.5M8 10.5V14M2 8h3.5M10.5 8H14M4 4l1.5 1.5M10.5 10.5L12 12M12 4l-1.5 1.5M5.5 10.5L4 12',
    police: 'M3 13L8 3l5 10M4.8 9.5h6.4',
    autre: 'M4 2h5l3.5 3.5V14H4zM9 2v3.5h3.5',
    fenetreReduire: 'M3 8h10',
    fenetreAgrandir: 'M3.5 3.5h9v9h-9z',
    fenetreRestaurer: 'M3.5 5.5h7v7h-7zM5.5 5.5v-2h7v7h-2',
  } as const
  export type NomDIcone = keyof typeof DESSINS
</script>

<script lang="ts">
  let {
    nom,
    taille = 16,
    trait = 1.6,
  }: { nom: NomDIcone; taille?: number; trait?: number } = $props()
</script>

<svg
  width={taille}
  height={taille}
  viewBox="0 0 16 16"
  fill="none"
  stroke="currentColor"
  stroke-width={trait}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={DESSINS[nom]} />
</svg>
