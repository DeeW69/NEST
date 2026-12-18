# NEST — Native Desktop Container Manager

**Your desktop. Your territory.**

NEST organise le bureau Windows en containers natifs, libres et superposables, qui
regroupent applications, raccourcis, fichiers et dossiers. 100 % Rust, Win32 natif,
local, sans télémétrie, sans compte, sans droits administrateur.

> État : **V0.2.0 — Functional Desktop Containers**, plus les travaux « UI Refinement
> & Adaptive Theme Engine » non encore publiés (section « Non publié » du
> [CHANGELOG.md](CHANGELOG.md)). Fonctionnalités vérifiées automatiquement sur une
> instance isolée ; les tests manuels (souris, clavier, Narrateur, vrai bureau)
> restent à effectuer : voir [docs/VALIDATION-V0.2.md](docs/VALIDATION-V0.2.md) et
> [docs/VALIDATION-UI.md](docs/VALIDATION-UI.md). Projet en développement, pas encore
> de version stable. Feuille de route : [docs/ROADMAP.md](docs/ROADMAP.md).

## Objectifs

- Des containers de bureau **indépendants**, que l'on place, redimensionne,
  superpose et minimise librement.
- Une application **native et légère** : aucun navigateur embarqué, aucun serveur,
  aucune scrutation permanente (CPU nul au repos).
- **Sans risque pour les fichiers** : un élément de container est une référence.
- Compatible avec Explorer.exe et avec un shell alternatif.

## Fonctionnalités disponibles

- Containers en fenêtres natives : création, suppression, duplication, déplacement,
  redimensionnement, chevauchement, ordre de superposition, verrouillage,
  minimisation au titre, absents de la barre des tâches et d'Alt+Tab.
- Grille interne par container (1 × 1 à 8 × 8, sélecteur 8 × 8), modes Auto Resize
  et Fixed Size.
- Éléments : glisser-déposer OLE depuis le bureau ou l'Explorateur, ajout par boîte
  de dialogue, icônes natives, lancement, réorganisation et transfert entre
  containers, menu d'élément (emplacement, renommer, retirer, propriétés).
- Mode Organisation facultatif pour les raccourcis du bureau (confirmation
  explicite, restauration possible).
- Personnalisation : titre avec emojis, couleurs, opacité, bordure, rayon, ombre,
  disposition.
- Interface : thème Système / Clair / Sombre (contraste élevé prioritaire), design
  system commun, fenêtre de paramètres et boîtes de dialogue NEST, menus et
  infobulles natifs au thème, accessibilité UI Automation.
- Persistance : configuration versionnée, écriture atomique, copie `.bak` et
  sauvegardes.

## Architecture technique

- **Langage** : Rust (édition 2021), crate `windows` 0.58 (API Win32 et COM).
- **Fenêtres** : Win32 natif. Containers en fenêtres en couches
  (`UpdateLayeredWindow`), ancrés dans l'ordre Z au-dessus du bureau, sans
  reparentage.
- **Rendu** : Direct2D et DirectWrite (texte, emojis couleur, icônes Segoe Fluent),
  DWM pour les coins arrondis et les ombres des fenêtres d'interface.
- **Shell** : OLE (`IDropTarget`), extraction d'icônes sur un thread STA dédié,
  `ShellExecuteExW`.
- **Accessibilité** : fournisseur UI Automation côté serveur.
- **Données** : JSON (`serde`), journal `tracing`.
- Un seul thread d'interface piloté par les messages Windows ; aucun minuteur
  permanent.

Décisions techniques : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) ; interface :
[docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md).

## Prérequis

- Windows 10 (1903 ou plus récent) ou Windows 11, x64.
- Rust stable avec la cible `x86_64-pc-windows-msvc` et les Build Tools Visual
  Studio (éditeur de liens MSVC).

## Compiler et lancer

```powershell
cargo build --release
.\target\release\nest.exe
```

NEST apparaît dans la zone de notification. Au premier lancement, deux containers de
démonstration sont créés ; ensuite la configuration enregistrée est restaurée.

## Utilisation

| Action | Geste |
|---|---|
| Déplacer | glisser la barre de titre |
| Redimensionner | glisser un bord ou un coin |
| Minimiser / restaurer | bouton à droite du titre, ou double-clic sur le titre |
| Personnaliser (titre, emojis, couleurs, opacité, disposition) | bouton ⚙ ou clic droit › Paramètres… |
| Choisir la grille (1 × 1 à 8 × 8) | clic droit › Grille…, ou bouton GRID du panneau |
| Ajouter des éléments | glisser depuis le bureau ou l'Explorateur, ou clic droit › Ajouter |
| Lancer un élément | double-clic |
| Réorganiser, transférer vers un autre container | glisser l'élément (Ctrl+clic : multi-sélection) |
| Ouvrir l'emplacement, renommer, retirer, propriétés | clic droit sur l'élément |
| Passer devant les autres containers | cliquer dessus |
| Thème de l'interface (Système, Clair, Sombre) | paramètres d'un container, ou clic droit sur l'icône de notification |
| Verrouiller, ordre, dupliquer, supprimer | clic droit sur le container |
| Créer, tout afficher/masquer/minimiser/verrouiller, restaurer les raccourcis rangés, quitter | clic droit sur l'icône de notification |

Un élément de container est une **référence** : le retirer, ou supprimer le container,
ne touche jamais au fichier, au raccourci ou à l'application d'origine. Seul le mode
Organisation (raccourcis `.lnk` / `.url` du bureau, confirmation explicite à chaque
fois) déplace un raccourci, et il peut toujours être remis sur le bureau
([docs/PERSISTENCE.md](docs/PERSISTENCE.md)).

## Données

`%LOCALAPPDATA%\NEST\` : `containers.json` (+ `.bak`, `backups\`), `shortcuts\` et
`organize-journal.log` (mode Organisation), `logs\nest.log`.

## Tests

Tests automatisés (exécutés aussi par la CI GitHub Actions) :

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

Vérifications locales sur une **instance isolée** (dossier de données temporaire,
canal d'automatisation `NEST_AUTOMATION=1`). Elles ouvrent des fenêtres et ne
tournent donc pas dans la CI :

```powershell
cargo build --release --examples
.\tests\run-automation.ps1 -Exe target\release\nest.exe -Ctl target\release\examples\nestctl.exe -Commands @('list')
# Mesures (démarrage, CPU au repos, mémoire, handles, GDI/USER, boucle de fuites) :
.\tests\measure.ps1 -Exe target\release\nest.exe -Ctl target\release\examples\nestctl.exe
# Sonde de non-régression sur une instance lancée :
.\target\release\examples\probe.exe <pid>
```

Les validations manuelles (gestes réels, Narrateur, DPI réel, multi-écrans) sont
listées dans `docs/VALIDATION-*.md` et ne sont pas automatisées.

## Limitations connues

- Pas de démarrage automatique avec Windows (prévu en V0.3.0).
- Pas d'import / export de configuration (prévu en V0.3.0).
- Tests manuels en attente : voir `docs/VALIDATION-V0.2.md` et
  `docs/VALIDATION-UI.md`.
- Menus sombres : API uxtheme non documentée (Windows 10 1903 et plus récent) ;
  apparence système sinon.
- Testé sur Windows 11 uniquement à ce jour.

## Contribuer et sécurité

[CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md).

Autres documents : GRID [docs/GRID.md](docs/GRID.md) · glisser-déposer
[docs/DRAGDROP.md](docs/DRAGDROP.md) · persistance
[docs/PERSISTENCE.md](docs/PERSISTENCE.md).
