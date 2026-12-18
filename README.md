# NEST — Native Desktop Container Manager

**Your desktop. Your territory.**

NEST organise le bureau Windows en containers natifs, libres et superposables, qui
regroupent applications, raccourcis, fichiers et dossiers. 100 % Rust, Win32 natif,
local, sans télémétrie, sans compte, sans droits administrateur.

> État : **V0.2.0 — Functional Desktop Containers**. Fonctionnalités vérifiées
> automatiquement sur une instance isolée ; les tests manuels (souris, clavier, vrai
> bureau) restent à effectuer : voir [docs/VALIDATION-V0.2.md](docs/VALIDATION-V0.2.md).
> Interface : thème Système / Clair / Sombre, design system, accessibilité UI
> Automation ; validation dans [docs/VALIDATION-UI.md](docs/VALIDATION-UI.md).
> Voir aussi [docs/ROADMAP.md](docs/ROADMAP.md) et [CHANGELOG.md](CHANGELOG.md).

## Compiler et lancer

Prérequis : Rust stable, cible `x86_64-pc-windows-msvc`.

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

## Développement

```powershell
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --examples
# Tests d'interface sur une instance isolée (ne touche pas à votre NEST) :
.\tests\run-automation.ps1 -Exe target\release\nest.exe -Ctl target\release\examples\nestctl.exe -Commands @('list')
# Mesures (démarrage, CPU au repos, mémoire, handles, GDI/USER, boucle de fuites) :
.\tests\measure.ps1 -Exe target\release\nest.exe -Ctl target\release\examples\nestctl.exe
```

Architecture et décisions : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) ·
GRID : [docs/GRID.md](docs/GRID.md) · glisser-déposer : [docs/DRAGDROP.md](docs/DRAGDROP.md) ·
persistance : [docs/PERSISTENCE.md](docs/PERSISTENCE.md) ·
design system et thèmes : [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md).
