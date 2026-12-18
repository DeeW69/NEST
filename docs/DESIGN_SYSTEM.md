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

## Adaptive Theme Engine (`render/theme/`)

| Mode | Comportement |
|---|---|
| `System` (défaut) | suit le thème des **applications** Windows : `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme` (0 = sombre, 1 = clair), **lecture seule** |
| `Light` / `Dark` | thème forcé |

- **Secours** si la valeur est absente ou illisible : `SystemUsesLightTheme`, puis
  sombre (identité de référence de NEST, celle du sélecteur GRID).
- **Contraste élevé** : prioritaire sur tous les modes ; la palette est construite à
  partir des couleurs système (`GetSysColor`).
- **Détection** : `WM_SETTINGCHANGE` (dont `ImmersiveColorSet`) et
  `WM_SYSCOLORCHANGE` reçus par la fenêtre principale (fenêtre de premier niveau
  cachée, qui reçoit les diffusions). Aucune scrutation : à chaque message, deux
  valeurs du registre sont relues. Si le thème effectif change, les fenêtres
  ouvertes sont redessinées sur place (pas de recréation, pas de redémarrage).
- **Préférence persistante** : `preferences.theme` dans `containers.json` (champ
  ajouté avec valeur par défaut : les fichiers V0.2.0 restent lisibles).
- **Choix** : zone de notification › Thème de l'interface (Système / Clair /
  Sombre), et panneau de paramètres.
- NEST ne modifie jamais le thème Windows ni le registre.
- Les couleurs des containers ne dépendent pas du thème.

Tests : `resolve` (pur) couvre le suivi du système, le secours, les modes forcés et le
contraste élevé. Sur instance isolée, `theme-simulate` remplace la *lecture* de
`AppsUseLightTheme` et envoie le vrai `WM_SETTINGCHANGE` : le changement est appliqué
sans redémarrage. Un vrai changement du thème Windows reste un test manuel.

## Fenêtre de paramètres (`ui/settings/`)

| Fichier | Rôle |
|---|---|
| `model.rs` | copie éditable du container (titre, style, grille, verrou, réduction), curseurs et interrupteurs décrits par des tables |
| `layout.rs` | géométrie pure : sections, cartes, widgets, ordre de tabulation, hit-test ; testée à 96/120/144/192 DPI (tout tient, aucun chevauchement) |
| `render.rs` | dessin Direct2D à partir du layout, du modèle et des états |
| `mod.rs` | fenêtre Win32, entrées souris/clavier, champs EDIT natifs, automatisation |

- **Cadre** : `WS_POPUP | WS_THICKFRAME`, toute la fenêtre est zone cliente
  (`WM_NCCALCSIZE`) ; barre de titre dessinée (déplacement via `HTCAPTION`), bordures
  de redimensionnement (`WM_NCHITTEST`), coins arrondis, bordure et ombre DWM
  (`DwmExtendFrameIntoClientArea`). Taille minimale 760 × 640 (en pixels logiques).
- **Rendu** : la surface D2D logicielle existante est recopiée par `BitBlt` dans
  `WM_PAINT` (fenêtre opaque, non *layered*). Aucun rendu au repos.
- **Saisie** : titre, HEX et R/V/B sont de vrais contrôles EDIT (IME, Win + .,
  presse-papiers, lecteurs d'écran), colorés via `WM_CTLCOLOREDIT`.
- **Clavier** : Tab / Maj+Tab, Ctrl+Tab entre sections, Espace/Entrée, flèches,
  Pg↑/Pg↓, Début/Fin, Échap = Annuler (ou annule la prévisualisation de grille),
  Entrée dans un champ = Terminé.
- **Boutons** : Terminé (applique et enregistre), Annuler (restaure l'état
  d'ouverture), Réinitialiser (apparence et disposition par défaut après
  confirmation ; titre, grille et comportement conservés), Fermer (= Terminé).
- **Thème** : le sélecteur Système / Clair / Sombre de la barre latérale ; un
  changement de thème redessine la fenêtre ouverte sans perdre les modifications en
  cours. L'aperçu du titre garde les couleurs du container.

- **États** : Normal, Hover, Pressed, Focused (anneau visible seulement en
  navigation clavier), Selected (navigation, options, pastille courante),
  Disabled (« Réinitialiser » quand il n'y a rien à rétablir : grisé, ignoré par Tab,
  par le clic et par UI Automation).
- Le contrôle segmenté passe en taille Caption quand un libellé ne tient pas
  (sélecteur de thème de la barre latérale).

Limite connue : le survol de la grille ne se teste en automatisation qu'au moment
du survol (le vrai curseur étant ailleurs, Windows envoie aussitôt `WM_MOUSELEAVE`).

## Sélecteur GRID (`ui/picker.rs`, `render/draw.rs`)

- Même matrice 8 × 8, mêmes interactions (survol = prévisualisation, clic ou
  Entrée = valider, Échap / clic extérieur = annuler, flèches).
- Couleurs du thème : surface, bordure, cases `interactive`, sélection `accent`
  à 90 %, taille actuelle cerclée d'accent ; texte principal et secondaire. Le
  sombre reprend l'aspect historique, le clair en est l'équivalent.
- Tailles : tokens `PICKER_CELL` (22), `PICKER_HEADER`, `PICKER_FOOTER`,
  `SPACE_M`, `SPACE_XS`, `RADIUS_POPUP`, `RADIUS_SMALL`, ombre `SHADOW_MARGIN` /
  `SHADOW_ALPHA` (composant `shadow`), typographie `BODY_STRONG` et `CAPTION`.
- Placement (fonction pure `place`, testée) : sous le bouton ou au curseur, dans
  la zone de travail du moniteur qui contient ce point (ou le plus proche) ;
  retournement au-dessus / à gauche quand la place manque ; le panneau ne sort
  jamais de la zone de travail, seule l'ombre transparente peut déborder.
- La fenêtre est créée directement sur le moniteur visé avec son DPI
  (`GetDpiForMonitor`), puis suit `WM_DPICHANGED`.
- UI Automation : la matrice est un élément « Taille de la grille » de valeur
  « 5 × 4 », modifiable.

## Boîtes de dialogue (`ui/dialog.rs`)

Fenêtre modale `NEST.Dialog` (cadre personnalisé comme les paramètres, DWM pour
coins, bordure et ombre). Largeur 440 px à 96 DPI ; icône 24 px (info / avertissement
en accent, erreur en `danger`) ; titre `SUBTITLE`, message `BODY` mesuré par
DirectWrite ; champ natif de hauteur `CONTROL_H` pour la saisie ; pied `FOOTER_H`
sur `background` avec bordure haute ; boutons de largeur ≥ `BUTTON_MIN_W`, Annuler à
gauche du bouton principal (Primary, ou Danger pour une suppression).

| API | Usage |
| --- | --- |
| `confirm` | Remettre les raccourcis, ranger dans NEST, réinitialiser |
| `confirm_danger` | Supprimer un container (focus initial sur Annuler) |
| `inform` / `error` | À propos, avis de démarrage, élément introuvable, erreurs |
| `ask` | Renommer un élément |

Le propriétaire (fenêtre de paramètres ou fenêtre principale) est désactivé pendant
la boucle modale. Les couleurs suivent `theme::current()` et sont rafraîchies au
changement de thème ; les couleurs des containers ne sont jamais lues ni modifiées.

## Contrôles natifs conservés (`ui/native_theme.rs`)

Menus contextuels, menu de la zone de notification et infobulles restent natifs
(accessibilité et compatibilité complètes). Ils suivent le thème : menus via
`SetPreferredAppMode` / `FlushMenuThemes` (uxtheme, ordinaux 135/136, build ≥ 18362,
portée limitée au processus), infobulles via `SetWindowTheme("DarkMode_Explorer")`.
En contraste élevé, l'apparence système est conservée.
## Accessibilité (`ui/uia.rs`)

Les contrôles dessinés sont exposés à UI Automation (Narrateur, NVDA, Accès vocal,
outils de test) par un fournisseur côté serveur (`WM_GETOBJECT`) :

| Contrôle | Type UIA | Motif |
|---|---|---|
| Boutons, Fermer, pastilles de couleur | Button | Invoke |
| Interrupteurs | Button | Toggle |
| Curseurs, barre de teinte | Slider | RangeValue (bornes et pas) |
| Sections, options segmentées (thème, couleur, dimensionnement) | TabItem / RadioButton | SelectionItem |
| Grille 8 × 8 | Custom | Value (« 5 × 4 », modifiable) |
| Carré saturation / luminosité | Custom | Value (« #3366CC », modifiable) |
| Titre, HEX, R / V / B | Edit natif | nommé par Dynamic Annotation |

- Chaque fenêtre décrit ses contrôles en une liste de nœuds recalculée à la
  demande (jamais désynchronisée) ; aucune mise en cache, aucun thread.
- `ProviderOptions_UseComThreading` : le thread d'interface est un STA, COM y
  ramène les appels des clients.
- Les actions demandées par un client sont postées à la fenêtre et exécutées par
  sa boucle de messages (un bouton peut fermer la fenêtre).
- Un événement de focus UIA est émis quand le contrôle focalisé change.
- Vérifié avec `examples/uia_probe.rs` (client UIA dans un autre processus) :
  noms, types, états, bornes, Invoke, Toggle, Select, SetValue, valeur hors bornes
  refusée.

**Animations** : NEST n'en a aucune (les états changent au message suivant), donc
rien à désactiver quand Windows réduit les animations ; aucun rendu au repos.
**Contraste élevé** : prioritaire sur tous les modes, palette lue dans les
couleurs système ; vérifié par `theme-simulate contrast` (simulation en lecture
seule, le réglage Windows n'est pas modifié).
