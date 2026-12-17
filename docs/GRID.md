# GRID — disposition interne des containers (V0.2.0)

GRID permet de choisir, pour chaque container, une grille interne de
**colonnes × lignes** entre 1 × 1 et 8 × 8 (64 configurations, 64 emplacements visibles
au maximum). GRID ne concerne que l'intérieur du container : position sur le bureau,
chevauchement, Z-order, verrouillage, minimisation et intégration au bureau ne sont
pas affectés.

## Modules

| Fichier | Rôle | État |
|---|---|---|
| [src/container/grid.rs](../src/container/grid.rs) | `GridSize`, `GridConfig`, calcul de disposition `GridLayout` | ✅ testé |
| [src/container/grid_picker.rs](../src/container/grid_picker.rs) | machine à états du sélecteur 8 × 8 | ✅ testé |
| [src/container/slots.rs](../src/container/slots.rs) | occupation des cellules (V0.3) | ✅ testé |
| [src/container/model.rs](../src/container/model.rs) | `Container::grid`, `Container::slots`, `apply_grid` | ✅ testé |
| popup Direct2D, menu, panneau, rendu des cellules | UI | ⬜ |

Toute la logique est pure (sans Win32) ; l'interface n'est qu'une couche mince qui
transmet souris et clavier au sélecteur et dessine son état.

## Modèle de données

```rust
pub struct GridSize { columns: u8, rows: u8 }      // privé : construit via GridSize::new (1..=8)

pub struct GridConfig {
    size: GridSize,          // colonnes × lignes validées
    pub auto_resize: bool,   // Auto Resize (true) / Fixed Size (false)
    icon_size: u16,          // 24..=256 px logiques, validé (défaut 48)
    pub spacing_x: u16,      // espacement horizontal (défaut 8)
    pub spacing_y: u16,      // espacement vertical (défaut 8)
    pub padding: u16,        // marges internes (défaut 12)
    pub show_labels: bool,   // nom des applications (défaut true)
}
```

Écart volontaire avec la structure proposée (`pub columns`, `pub rows`) : les dimensions
sont encapsulées dans `GridSize`, dont le seul constructeur valide 1..=8. Une grille
invalide ne peut donc pas exister, même par erreur de programmation. Les attributs
futurs demandés (taille des icônes, espacements, marges, noms) sont déjà présents, car
le calcul Auto Resize en a besoin.

Défaut : 4 × 3, Auto Resize. Toutes les valeurs de longueur sont en pixels logiques
(96 DPI) et converties au rendu selon le DPI de l'écran du container.

Persistance V0.4 (non implémentée en V0.2) : `serde` avec `try_from` pour revalider les
dimensions à la lecture :

```json
"grid": { "columns": 4, "rows": 3, "auto_resize": true,
          "icon_size": 48, "spacing_x": 8, "spacing_y": 8, "padding": 12, "show_labels": true }
```

Les champs absents prendront leur valeur par défaut, et une valeur hors bornes sera
ramenée au défaut et journalisée.

## Calcul de la disposition

Cellule (px logiques) : sans libellé `icône × icône` ; avec libellé
`1,5·icône × (icône + 4 + 32)`.

```
largeur = 2·marge + colonnes·cellule_l + (colonnes − 1)·espacement_x
hauteur = 2·marge + lignes·cellule_h   + (lignes − 1)·espacement_y
```

Exemple 4 × 3, icône 48, libellés : 336 × 292 px à 100 %, 504 × 438 à 150 %,
672 × 584 à 200 %.

- **Auto Resize** : la zone de contenu prend exactement cette taille ; la fenêtre prend
  `largeur × (barre de titre + hauteur)`. Seules la largeur et la hauteur déployée
  changent, jamais la position. Si le container est minimisé, il reste minimisé et
  retrouvera la nouvelle hauteur au déploiement.
- **Fixed Size** : la fenêtre garde sa taille. L'icône est réduite à la plus grande taille
  comprise entre 24 px et la taille configurée qui fait tenir la grille ; elle n'est
  jamais agrandie. En dessous de 24 px, la grille garde 24 px et le contenu **défile**
  (`GridLayout::scroll_max`).

## Excédent et ordre des éléments

`Slots` est une liste en ordre ligne par ligne (`Option<ItemId>` par cellule),
indépendante de la taille de grille :

- changer la grille ne supprime jamais rien ; les cellules au-delà de
  `colonnes × lignes` deviennent des **lignes supplémentaires accessibles par
  défilement**, dans le même ordre ;
- une cellule peut être laissée vide volontairement ;
- déplacer vers une cellule vide déplace ; vers une cellule occupée, échange ;
- `place` sur une cellule occupée renvoie l'ancien occupant (jamais perdu
  silencieusement) ; `insert` décale jusqu'au premier trou ;
- `transfer` (entre containers) échange avec l'occupant éventuel de la cible.

Note : l'ordre linéaire est conservé. Une même cellule *linéaire* peut changer de
position (colonne, ligne) quand le nombre de colonnes change, comme dans une grille
d'icônes Android.

## Sélecteur

Matrice 8 × 8. Coordonnées 1-indexées depuis l'origine (1, 1).

| Événement | Effet |
|---|---|
| ouverture | curseur clavier sur la taille actuelle |
| survol (c, r) | surbrillance de (1, 1) à (c, r), libellé « c × r — n emplacements », prévisualisation |
| sortie de la matrice | prévisualisation revient à la taille d'origine |
| clic | valide |
| flèches | déplacent la cellule active, bornées à 1..8 |
| Entrée | valide la cellule active |
| Échap / perte du focus / clic extérieur | annule ; la taille d'origine est restaurée |

La prévisualisation appliquera temporairement la taille au rendu du container (et, en
Auto Resize, à sa taille), puis la restaurera en cas d'annulation. Aucune donnée n'est
modifiée avant validation.

UI prévue : popup `WS_POPUP | WS_EX_TOOLWINDOW` rendue en Direct2D, ouverte depuis le
menu contextuel (« Grille… ») et le panneau de personnalisation. Cellules carrées
d'environ 18 px logiques, palette industrielle NEST (cellule active : accent bleu
`#2F8FFF`), libellé en DirectWrite sous la matrice. Contrairement aux containers, la popup
prend le focus clavier le temps de la sélection, puis se ferme. Aucune boucle de rendu :
on ne redessine que lorsque la cellule survolée change.
