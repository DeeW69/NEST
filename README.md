# NEST — Native Desktop Container Manager

**Your desktop. Your territory.**

[![CI](https://github.com/DeeW69/NEST/actions/workflows/ci.yml/badge.svg)](https://github.com/DeeW69/NEST/actions/workflows/ci.yml)
![Windows 11 validé](https://img.shields.io/badge/Windows-11%20valid%C3%A9-0078D4)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-green)](LICENSE)

Un bureau qui vous ressemble : posez des containers où vous voulez, glissez-y vos
raccourcis, fichiers et dossiers, puis retrouvez-les sans fouiller dans une pile
d’icônes. NEST tourne localement sur Windows, en Rust et Win32 natif, sans compte,
sans télémétrie et sans droits administrateur.

**Les fichiers restent à leur place.** Un container conserve des références :
ajouter ou retirer une icône ne déplace ni ne supprime son original.

## Découvrir NEST

| Organiser | Personnaliser | Garder le contrôle |
|---|---|---|
| Déplacer, superposer et minimiser des containers indépendants. | Choisir la grille, les couleurs, l’opacité, les titres et le thème. | Retrouver un élément déplacé, restaurer sa configuration et quitter sans modifier le shell. |

Le [bureau NEST](docs/DESKTOP-ENGINE.md) est une option expérimentale : il affiche
le fond d’écran et les icônes libres, sans les doublons déjà rangés dans les
containers. Il est désactivé par défaut.

**Pour commencer :** [compiler et lancer](#compiler-et-lancer) ·
[gestes essentiels](#utilisation) · [limitations](#limitations-connues) ·
[feuille de route](docs/ROADMAP.md) · [changements](CHANGELOG.md)

> État : **v0.3.0 — release stable pour Windows 11**. Les gestes réels ont été
> validés sur Windows 11 avec Explorer ; l’enregistrement dans un dossier rangé
> a aussi été vérifié avec Word et Excel sur un poste à shell tiers. Le bureau
> NEST reste facultatif et expérimental. Voir le [bilan de validation](docs/VALIDATION-STABILISATION.md)
> et les [limitations](#limitations-connues).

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
- Chaque élément référence un vrai fichier ou dossier Windows : renommé ou déplacé
  hors de NEST sur le même volume, il est retrouvé automatiquement ; sinon il est
  signalé (pastille « ! ») et peut être rattaché à son nouvel emplacement. Copier le
  chemin, créer un vrai dossier, renommer sur le disque, envoyer à la Corbeille
  (distinct de « Retirer du container »).
- Un container est une organisation visuelle : ajouter, retirer ou déplacer un
  élément ne touche jamais au disque.
- Bureau NEST (facultatif, prototype) : NEST dessine lui-même le fond d'écran et les
  icônes libres du bureau, sans celles rangées dans un container, au-dessus du bureau
  de n'importe quel shell (Explorer, WinRust…) sans le modifier. Arrêt ou crash de
  NEST : le bureau du shell réapparaît, complet.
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

La [release Windows x64](https://github.com/DeeW69/NEST/releases/tag/v0.3.0)
fournit une archive portable. Décompressez-la, puis lancez `nest.exe`.
Pour compiler le projet depuis les sources :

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
| Ouvrir l'emplacement, copier le chemin, renommer, retirer, propriétés | clic droit sur l'élément |
| Rattacher un élément introuvable (pastille « ! ») | clic droit › Indiquer le nouvel emplacement… |
| Renommer ou supprimer l'original sur le disque | clic droit › Renommer sur le disque… / Supprimer du disque… (Corbeille) |
| Créer un vrai dossier et l'ajouter | clic droit sur le container › Nouveau dossier… |
| Passer devant les autres containers | cliquer dessus |
| Thème de l'interface (Système, Clair, Sombre) | paramètres d'un container, ou clic droit sur l'icône de notification |
| Verrouiller, ordre, dupliquer, supprimer | clic droit sur le container |
| Créer, tout afficher/masquer/minimiser/verrouiller, restaurer les raccourcis rangés, quitter | clic droit sur l'icône de notification |
| Masquer les icônes rangées du bureau (bureau NEST) | clic droit sur l'icône de notification › Bureau NEST : masquer les icônes rangées |
| Ranger une icône du bureau NEST | la glisser sur un container, ou clic droit › Ranger dans un container |
| Déplacer des icônes du bureau NEST | les glisser (grille : clic droit sur le fond › Aligner les icônes sur la grille ; Réorganiser les icônes pour revenir aux colonnes) |
| Sélectionner sur le bureau NEST | clic, Ctrl+clic, rectangle depuis une zone vide, Ctrl+A, flèches ; F2 pour renommer, Entrée pour ouvrir |
| Remettre un élément d'un container sur le bureau NEST | le glisser du container vers le bureau NEST |

Un élément de container est une **référence** vers un fichier ou dossier Windows réel,
accessible par toutes les applications même quand NEST est arrêté. Le retirer, ou
supprimer le container, ne touche jamais au fichier, au raccourci ou à l'application
d'origine ; seules les actions « … sur le disque » le modifient, après confirmation.
L'ancien mode Organisation n'est plus proposé ; les raccourcis qu'il avait rangés
peuvent toujours être remis sur le bureau ([docs/PERSISTENCE.md](docs/PERSISTENCE.md)).

Sans le bureau NEST, un élément du bureau rangé dans un container reste aussi visible
comme icône libre : NEST ne cache ni ne déplace aucun fichier. Avec le bureau NEST, il
n'est plus dessiné parmi les icônes libres, et reste visible partout ailleurs
(gestionnaires de fichiers, boîtes Ouvrir / Enregistrer, PowerShell). Voir
[docs/DESKTOP-ENGINE.md](docs/DESKTOP-ENGINE.md) (D17).

## Données

`%LOCALAPPDATA%\NEST\` : `containers.json` (+ `.bak`, `backups\`), `desktop-filter.txt`, `shortcuts\` et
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

- Pas encore de démarrage automatique avec Windows ni d'import / export de configuration.
- Certaines validations d’interface restent à faire : voir
  [le bilan de stabilisation](docs/VALIDATION-STABILISATION.md) et
  [la validation UI](docs/VALIDATION-UI.md).
- Menus sombres : API uxtheme non documentée (Windows 10 1903 et plus récent) ;
  apparence système sinon.
- Un original déplacé vers un autre volume, ou copié puis supprimé, n'est pas suivi
  automatiquement : il est signalé et se rattache en un clic.
- Un container affiche ses éléments, pas le contenu des dossiers référencés.
- Bureau NEST (prototype, désactivé par défaut) : fonds animés recouverts, pas de
  menu complet du shell, environ 35 Mo de mémoire en plus. Validé sous Explorer
  sur un écran dans une VM ; plusieurs écrans réels et la parole du Narrateur
  restent à vérifier.
- Testé sur Windows 11 uniquement à ce jour.

## Contribuer et sécurité

[CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md).

## Licence

NEST est distribué sous [licence MIT](LICENSE).

Autres documents : GRID [docs/GRID.md](docs/GRID.md) · glisser-déposer
[docs/DRAGDROP.md](docs/DRAGDROP.md) · persistance
[docs/PERSISTENCE.md](docs/PERSISTENCE.md).
