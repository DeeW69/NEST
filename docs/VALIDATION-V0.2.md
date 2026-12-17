# Validation V0.2.0 — Functional Desktop Containers

Environnement : Windows 11 Home 10.0.26300, Rust 1.97.1 (MSVC), build Release, shell
alternatif « rust-explorer » (fenêtre `Progman` « rs-desktop »).

## Tests automatisés

| Vérification | Moyen | Résultat |
|---|---|---|
| 87 tests unitaires (modèle, GRID, disposition, hit-test, DPI, persistance, Organisation, icônes, lancement, glisser-déposer) | `cargo test` | ✅ 0 échec |
| Lint | `cargo clippy --all-targets -- -D warnings` | ✅ 0 avertissement |
| Format | `cargo fmt --check` | ✅ |
| Non-régression V0.1 (barre des tâches, Alt+Tab, focus, Z-order, minimisation) | `probe <pid>` sur instance isolée | ✅ 0 échec |
| Panneau, sélecteur GRID, dépôt OLE réel, icônes, lancement, menu d'élément, persistance, Organisation sur faux bureau | `tests/run-automation.ps1` (instance isolée, captures PNG) | ✅ — détail dans [CHANGELOG.md](../CHANGELOG.md) |

Ces tests n'utilisent jamais la souris ni le clavier réels : les commandes
d'automatisation appellent les gestionnaires internes de NEST, et les dépôts utilisent
de vrais objets de données du Shell.

## Tests manuels — à effectuer

Aucun de ces points n'est considéré comme validé tant qu'il n'a pas été réellement
effectué. Cocher au fur et à mesure.

### Rendu et barre de titre
- [ ] Titre avec emojis couleur lisible ; ⚙ et ― réagissent au survol et au clic.
- [ ] Opacité du fond à 30 % : le bureau est visible derrière, texte et icônes restent nets.
- [ ] Container minimisé : ⚙ reste accessible ; double-clic sur le titre restaure.

### Panneau de personnalisation
- [ ] Clic réel sur ⚙ → le panneau s'ouvre à côté du container.
- [ ] Titre : saisie d'emojis par Win + . ; le container se met à jour en direct.
- [ ] Couleurs : sélecteur de couleur Windows et saisie HEX / RGB.
- [ ] Tab, Entrée, Échap ; Annuler restaure l'état d'ouverture ; Réinitialiser.
- [ ] Déplacement du panneau sur un écran d'un autre DPI.

### GRID
- [ ] Clic droit › Grille… : survol = prévisualisation, clic = validation 3 × 4.
- [ ] Échap et clic à l'extérieur annulent sans effet ; flèches + Entrée.
- [ ] Fixed Size avec plus d'éléments que de cases : défilement à la molette, barre
      de défilement, aucun élément perdu.

### Glisser-déposer et éléments
- [ ] Glisser une application depuis le bureau rs-desktop vers un container
      (l'original reste sur le bureau).
- [ ] Glisser un dossier depuis le bureau, puis depuis l'Explorateur.
- [ ] Survol prolongé d'un container minimisé : il se déploie, puis se replie.
- [ ] Réorganiser à la souris, échanger, Ctrl+clic multi-sélection, transférer vers un
      autre container.
- [ ] Clic droit › Ajouter (fichiers / dossiers).
- [ ] Les icônes réelles s'affichent (exe, `.lnk`, dossier).
- [ ] Double-clic : l'application se lance ; une cible supprimée est signalée.
- [ ] Menu d'élément : Ouvrir l'emplacement, Renommer dans NEST, Retirer (le fichier
      reste en place), Propriétés.

### Persistance et mode Organisation
- [ ] Quitter puis relancer NEST : tout est retrouvé (positions, couleurs, grilles,
      éléments, minimisé, verrouillé, ordre).
- [ ] Fermeture de session Windows puis reconnexion.
- [ ] Mode Organisation sur un raccourci du vrai bureau (confirmation affichée) puis
      « Restaurer sur le bureau » ; « Restaurer les raccourcis rangés » depuis la zone de
      notification.

### Shell et cohabitation
- [ ] Win + D, puis réouverture d'une application : containers toujours derrière.
- [ ] Usage d'une journée avec rs-desktop : aucun vol de focus, aucune gêne du shell.
- [ ] Changement d'écran / de résolution : aucun container inaccessible.
