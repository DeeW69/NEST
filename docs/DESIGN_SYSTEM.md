# NEST Design System

Identité graphique commune à toutes les surfaces dessinées par NEST : panneau de
paramètres, sélecteur GRID, boîtes de dialogue, infobulles. Le sélecteur GRID est la
référence visuelle.

Les **containers** gardent leurs propres couleurs (style de chaque container) : le
thème de l'interface ne les modifie jamais.

## Organisation

```
src/render/
├── design/
│   ├── tokens.rs        espacements, rayons, épaisseurs, hauteurs, états (pixels logiques)
│   ├── palette.rs       rôles de couleur (Palette) + états dérivés (pressé, survol accent…)
│   ├── typography.rs    styles de texte (Segoe UI Variable si présent, sinon Segoe UI)
│   ├── metrics.rs       Scale (DPI) et RectF (rectangles en pixels physiques)
│   ├── painter.rs       primitives Direct2D/DirectWrite partagées
│   └── components/      button, toggle, slider, text_input, color_picker,
│                        navigation, segmented, tooltip
└── theme/
    ├── dark.rs, light.rs  palettes
    └── mod.rs             Theme (type + palette)
```

Adaptation de la structure proposée : le dossier existant `render/` est réutilisé
(pas de `rendering/`), `painter.rs` et `segmented.rs` sont ajoutés, et la liste
déroulante (`dropdown.rs`) est remplacée par un contrôle segmenté : tous les choix de
NEST ont deux à quatre options, plus lisibles côte à côte.

## Palettes

| Rôle | Sombre | Clair |
|---|---|---|
| Background | `#202226` | `#F4F5F7` |
| Surface | `#292D32` | `#FFFFFF` |
| Interactive | `#34383E` | `#E7E9ED` |
| Hover | `#40454D` | `#DDE1E7` |
| Border | `#454950` | `#D5D8DE` |
| Texte principal | `#F4F4F5` | `#202226` |
| Texte secondaire | `#A1A7B0` | `#626872` |
| Accent | `#3287E8` | `#1673D1` |
| Danger | `#EF6464` | `#DC4040` |
| Success | `#4CC38A` | `#218A59` |

États dérivés (calculés, pas de valeur dispersée) : pressé = survol mélangé 10 % vers
le texte ; accent survolé / pressé = accent mélangé 12 % / 24 % vers le texte ;
désactivé = opacité 45 %. Un test vérifie le contraste WCAG (texte ≥ 7:1, texte
secondaire ≥ 4,5:1).

## Composants

Composants sans état : chacun se dessine à partir d'un rectangle, d'une valeur et
d'un état `Interaction { hover, pressed, focused, selected, disabled }`. Le
propriétaire garde l'état et fait le hit-test ; les calculs (valeur d'un curseur sous
la souris, pas clavier, HSV ↔ RGB, cases de palette, segments) sont purs et testés.

| Composant | Rôle |
|---|---|
| `button` | Primary (accent), Secondary, Subtle, Danger ; bouton de barre de titre |
| `toggle` | interrupteur, remplace les cases à cocher |
| `slider` | curseur horizontal, valeur au pointeur, pas clavier (flèches, Pg↑/Pg↓, Début/Fin) |
| `text_input` | cadre d'un champ ; le texte reste un contrôle EDIT natif (IME, Win + ., presse-papiers, lecteurs d'écran) |
| `color_picker` | carré saturation/valeur, barre de teinte, pastilles, palette prédéfinie |
| `navigation` | élément de navigation latérale avec indicateur d'accent |
| `segmented` | 2 à 4 options exclusives |
| `tooltip` | bulle mesurée |

Le focus clavier est signalé par un anneau de 2 px (couleur du texte) à 2 px du
contrôle.
