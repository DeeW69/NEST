# NEST — Native Desktop Container Manager

**Your desktop. Your territory.**

NEST organise le bureau Windows en containers natifs, libres et superposables, qui
regroupent applications, raccourcis, fichiers et dossiers. 100 % Rust, Win32 natif,
local, sans télémétrie, sans compte, sans droits administrateur.

> État : **V0.1.0 — Foundation** (prototype d'intégration au bureau) ; V0.2.0 en cours
> (modèle **GRID** prêt, UI à venir). Voir [docs/ROADMAP.md](docs/ROADMAP.md),
> [CHANGELOG.md](CHANGELOG.md), [docs/GRID.md](docs/GRID.md) et
> [docs/VALIDATION-V0.1.md](docs/VALIDATION-V0.1.md).

## Compiler et lancer

Prérequis : Rust stable, cible `x86_64-pc-windows-msvc`.

```powershell
cargo build --release
.\target\release\nest.exe
```

NEST apparaît dans la zone de notification. Deux containers de démonstration sont créés.

## Utilisation (V0.1)

| Action | Geste |
|---|---|
| Déplacer | glisser la barre de titre |
| Redimensionner | glisser un bord ou un coin |
| Minimiser / restaurer | bouton à droite du titre, ou double-clic sur le titre |
| Passer devant les autres containers | cliquer dessus |
| Verrouiller, ordre, dupliquer, supprimer | clic droit sur le container |
| Créer, tout afficher/masquer/minimiser/verrouiller, quitter | clic droit sur l'icône de notification |

Supprimer un container ne touche jamais aux fichiers, raccourcis ou applications.

## Développement

```powershell
cargo fmt
cargo clippy --all-targets
cargo test
# NEST lancé en Release, puis :
cargo run --release --example probe
```

Données locales : `%LOCALAPPDATA%\NEST\` (journal dans `logs\`).
Architecture et décisions : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
