# Validation — UI Refinement & Adaptive Theme Engine (lots 1 à 7)

Environnement : Windows 11 Home 10.0.26300, écran 1920 × 1200 à 125 % (120 DPI),
Rust 1.97.1 (MSVC), build Release (`target\t\release\nest.exe`). Toutes les
vérifications ont été faites sur des **instances isolées** (dossier de données
temporaire, canal d'automatisation) : l'instance NEST de l'utilisateur, le registre
et le thème Windows n'ont pas été touchés. Aucune entrée souris ou clavier réelle n'a
été simulée sur le poste.

## Vérifications automatisées

| Vérification | Moyen | Résultat |
| --- | --- | --- |
| 121 tests unitaires et d'intégration (modèle, GRID, dispositions, hit-test, DPI, persistance, thèmes, contrastes WCAG, composants, placement du sélecteur GRID, UIA, boîtes de dialogue) | `cargo test --release` | ✅ 0 échec |
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` | | ✅ |
| Sonde de non-régression (containers hors barre des tâches, non activables, non topmost, superposition sous les applications, clic avant-plan sans vol du focus, minimiser / restaurer) | `examples/probe.exe <pid>` | ✅ 0 échec |
| Glisser-déposer externe (2 fichiers, nom avec emoji) et interne entre containers | `nestctl drop`, `drag` | ✅ |
| Persistance après redémarrage (grille 5 × 4, minimisé, couleurs, éléments) | `save`, redémarrage | ✅ |
| Annuler restaure l'aperçu en direct (couleur de fond) | `panel-hex`, `panel-cancel` | ✅ |
| Changement de thème dynamique Clair ↔ Sombre ↔ Système, fenêtres ouvertes redessinées en place | `theme-set`, `theme-simulate` | ✅ |
| Couleurs personnalisées des containers inchangées après changements de thème | `bg`, `theme-set`, `list` | ✅ |
| Fichiers sources intacts après glisser-déposer et retrait | `Test-Path` | ✅ |
| Fenêtre de paramètres : 4 sections en clair et en sombre | `panel-shot` | ✅ captures |
| Fenêtre de paramètres à 96, 120, 144 et 192 DPI (rendu hors écran) | `panel-shot-dpi` | ✅ captures |
| Sélecteur GRID clair / sombre, 96 à 192 DPI, quatre coins de l'écran | `picker-shot-dpi`, `picker <id> x y` | ✅ |
| Boîtes de dialogue (confirmation, suppression, information, erreur, saisie) clair / sombre, bascule de thème pendant l'affichage, clavier, clic, saisie Unicode, propriétaire désactivé | `dialog-*` | ✅ captures |
| Menus natifs clair / sombre | `menu-open`, `menu-shot` | ✅ captures |
| UI Automation : arborescence, noms, types, états, actions (paramètres, GRID, boîtes de dialogue) | `examples/uia_probe.exe` (autre processus) | ✅ |
| Contraste élevé (simulé dans le processus) | `theme-simulate contrast` | ✅ couleurs système |

## Ressources et performances

Mesures `tests\measure.ps1` (instance isolée, deux containers de démonstration) :

| Mesure | Résultat | Référence V0.1.0 (historique) |
| --- | --- | --- |
| Démarrage (log « starting » → « NEST ready ») | 18 à 24 ms sur 7 lancements ; 124 à 140 ms lors d'une série antérieure où la création de l'icône de notification et des infobulles natives prenait 10 à 18 ms chacune (ralentissement du système, non reproduit ensuite) | ≈ 18 ms |
| CPU au repos sur 10 s (après démarrage et après la boucle) | 0,0 ms | 0,0 ms |
| Working set après démarrage | 36,1 Mo | 12,1 Mo |
| Mémoire privée après démarrage | 18,1 Mo | 1,9 Mo |
| Handles / objets GDI / USER après démarrage | 249 / 27 / 12 | — |
| Boucle de 50 cycles (paramètres, section, sélecteur GRID, boîte de dialogue, thème clair puis sombre) | handles 272 → 274, GDI 33 → 33, USER 12 → 12, mémoire privée 24,3 → 21,7 Mo | — |
| Taille de l'exécutable Release | 774 Ko | 284 Ko |

Comparaison avec le commit `4b44747` (lot 3), compilé et mesuré dans les mêmes
conditions : démarrage 19 à 23 ms, working set 36,5 Mo, exécutable 698 Ko. Les lots
4 à 7 n'ont donc pas dégradé le démarrage ni la mémoire ; l'exécutable gagne 76 Ko
(fournisseur UI Automation, boîtes de dialogue, thème des contrôles natifs).

L'écart avec la V0.1.0 vient des fonctions ajoutées depuis : Direct2D et
DirectWrite (périphérique, polices variables, icônes Segoe Fluent), WIC pour les
icônes, OLE pour le glisser-déposer, design system, moteur de thème. Les handles
gagnent +2 sur 30 comme sur 50 cycles : valeur stable, pas une fuite proportionnelle.
Aucune animation permanente : CPU nul au repos.

## Tests manuels restant à effectuer

- [ ] Narrateur Windows : lecture des paramètres, du sélecteur GRID et des boîtes de
      dialogue, actions au clavier.
- [ ] Vrai mode Contraste élevé de Windows (seule une simulation interne a été testée).
- [ ] Souris réelle : survol / appui des boutons des boîtes de dialogue et des
      paramètres, glisser du cadre des boîtes de dialogue.
- [ ] Clavier réel : Tab / Maj+Tab / flèches / Entrée / Échap avec le focus Windows.
- [ ] Saisie Win + . (emojis) dans le titre et dans la boîte « Renommer ».
- [ ] Changement réel de DPI (déplacement entre écrans, changement d'échelle) et
      configuration multi-écrans à DPI mixtes.
- [ ] Changement réel du thème Windows (Paramètres › Personnalisation) avec NEST ouvert.
- [ ] Menus contextuels et infobulles en sombre sur le vrai bureau.
- [ ] Préférence « Effets d'animation » désactivée dans Windows.
