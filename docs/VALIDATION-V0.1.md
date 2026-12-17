# Validation V0.1.0 — Foundation

Environnement de test : Windows 11 Home 10.0.26300, Rust 1.97.1 (MSVC), build Release.
Shell : **shell alternatif** (Explorer.exe non lancé ; fenêtre `Progman` « rs-desktop »
sans `SHELLDLL_DefView`) → NEST en mode « desktop » ancré sur `Progman`.

## Tests automatisés

| Vérification | Moyen | Résultat |
|---|---|---|
| Modèle : minimiser/restaurer, hauteur mémorisée, verrou indépendant | `cargo test` | ✅ |
| Ordre de superposition (avant, arrière, suppression, duplication) | `cargo test` | ✅ |
| Repositionnement d'un container sur écran déconnecté | `cargo test` | ✅ |
| Hit-test (titre, bouton, bords, verrouillé, minimisé) | `cargo test` | ✅ |
| Métriques DPI 100 / 150 / 200 % | `cargo test` | ✅ |
| Icône 16 px / 32 px | `cargo test` | ✅ |

20 tests, 0 échec. `cargo clippy --all-targets` : 0 avertissement. `cargo fmt` appliqué.

## Tests runtime (`cargo run --release --example probe`, NEST lancé)

| Vérification | Résultat |
|---|---|
| Deux containers indépendants visibles | ✅ |
| `WS_EX_TOOLWINDOW`, sans `WS_EX_APPWINDOW` (absents barre des tâches / Alt+Tab) | ✅ |
| `WS_EX_NOACTIVATE`, non topmost | ✅ |
| Les 7 fenêtres d'applications visibles sont au-dessus de tous les containers | ✅ |
| Containers au-dessus de la fenêtre bureau | ✅ |
| Clic sur le container arrière → passe devant l'autre container | ✅ |
| … sans voler le premier plan, et toujours derrière les applications | ✅ |
| Double-clic titre → minimisé (240 → 30 px), x / y / largeur conservés | ✅ |
| L'autre container ne bouge pas | ✅ |
| Second double-clic → taille précédente restaurée | ✅ |
| Instance unique (2ᵉ lancement quitte) | ✅ |
| Arrêt propre via WM_CLOSE (journal « NEST stopped ») | ✅ |

## Mesures (Release, 2 containers)

| Mesure | Valeur |
|---|---|
| CPU au repos sur 10 s | 0,0 ms |
| Working set | 12,1 Mo |
| Mémoire privée | 1,9 Mo |
| Démarrage (log « starting » → « ready ») | ≈ 18 ms |
| Exécutable | 284 Kio |

## Non-régression après l'ajout du modèle GRID (V0.2 en cours)

Sonde runtime relancée en Release : 0 échec, working set 11,3 Mo.

## Non validé automatiquement — à valider manuellement

**Statut : en attente.** Aucun de ces points n'a encore été effectué ; ils ne sont pas
considérés comme validés.

Ces points demandent une vraie souris/clavier sur le bureau de l'utilisateur ; ils
n'ont **pas** été simulés pour ne pas perturber la session en cours.

- [ ] Glisser un container par son titre (y compris vers un autre écran).
- [ ] Redimensionner par les bords et les coins.
- [ ] Bouton de minimisation (–) et de restauration (˅) dans la barre de titre.
- [ ] Menu contextuel du container (clic droit) : verrouiller, premier/arrière-plan,
      dupliquer, supprimer (avec confirmation).
- [ ] Verrouillé : le container ne se déplace plus et ne se redimensionne plus.
- [ ] Menu de l'icône de notification : créer, afficher/masquer, déployer/minimiser,
      verrouiller/déverrouiller tout, à propos, quitter.
- [ ] **Win+D** : les containers restent visibles sur le bureau ; ils repassent derrière
      les applications quand on en rouvre une.
- [ ] Ouvrir une application : elle n'est jamais recouverte par un container.
- [ ] Changement de résolution / d'échelle DPI / mise en veille.
- [ ] Sous Explorer.exe (Windows 10 et 11) : non testé sur ce poste (shell alternatif).
