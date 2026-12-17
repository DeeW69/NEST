# NEST — Feuille de route

**Your desktop. Your territory.**

Légende : ✅ fait et vérifié · 🟡 partiel (voir note) · ⬜ à faire.

## V0.1.0 — Foundation — commit `0188ab3`

✅ Projet Rust · ✅ intégration au bureau · ✅ fenêtres natives · ✅ création / suppression ·
✅ déplacement libre · ✅ redimensionnement · ✅ chevauchement · ✅ Z-order ·
✅ minimisation au titre · ✅ restauration · ✅ coexistence avec les applications (sonde).

**Tests manuels en attente** : voir [VALIDATION-V0.1.md](VALIDATION-V0.1.md). Ils ne
sont pas considérés comme validés tant qu'ils n'ont pas été réellement effectués.

## V0.2.0 — Customization

| Fonctionnalité | État |
|---|---|
| Moteur de rendu Direct2D + DirectWrite (remplace GDI) | ⬜ |
| Titre personnalisé, Unicode, emojis couleur (ZWJ, sélecteurs de variation) | ⬜ |
| Couleurs RGB / HEX (fond, titre, texte, bordure) | ⬜ |
| Opacité du fond 0–100 % sans affecter textes et icônes | ⬜ |
| Bordure (épaisseur), coins arrondis, ombre | ⬜ |
| Taille et espacement des icônes, affichage des noms | 🟡 modèle prêt (`GridConfig`) |
| Panneau de personnalisation individuel, prévisualisation instantanée | ⬜ |
| **GRID — disposition interne par container** ([GRID.md](GRID.md)) | 🟡 modèle + logique ✅, UI ⬜ |

### GRID — détail

| Élément | État |
|---|---|
| `GridConfig` / `GridSize` validés (1–8 × 1–8, notation colonnes × lignes) | ✅ |
| Calcul Auto Resize (icônes, espacements, marges, libellés, DPI) | ✅ |
| Calcul Fixed Size (réduction des icônes bornée à 24 px logiques, défilement au-delà) | ✅ |
| Défilement interne : bornes de défilement, cellules hors capacité | ✅ (calcul) |
| Occupation des cellules : déplacer, échanger, vide volontaire, excédent conservé | ✅ (modèle, pour V0.3) |
| Machine à états du sélecteur 8 × 8 (survol, clic, flèches, Entrée, Échap, sortie) | ✅ |
| Popup Direct2D du sélecteur, cohérente avec l'identité NEST | ⬜ |
| Entrée « Grille… » du menu contextuel et du panneau de personnalisation | ⬜ |
| Rendu des cellules et défilement (molette) dans le container | ⬜ |

Les parties graphiques de la V0.2 démarrent après validation manuelle de la V0.1.

## V0.3.0 — Application Management

Glisser-déposer (bureau, explorateur, entre containers) · raccourcis `.lnk` / `.url` /
`.exe` / fichiers / dossiers · extraction et cache des icônes · lancement
(`ShellExecuteEx`) · réorganisation interne dans la GRID · transfert entre containers ·
renommer, ouvrir l'emplacement, propriétés. S'appuie sur `Slots` (GRID).

## V0.4.0 — Persistence

JSON versionné dans `%LOCALAPPDATA%\NEST\` (écriture atomique, sauvegarde de secours,
récupération après corruption, import / export) · restauration au démarrage, y compris
la GRID de chaque container · multi-écrans · DPI · démarrage automatique facultatif.
L'icône de notification est déjà présente depuis la V0.1.

## V0.5.0 — Stabilization

Tests fonctionnels, crash / récupération, Windows 10 et 11, Explorer et shell alternatif,
optimisation, documentation.

## V1.0.0 — Release

Version stable, exécutable portable, installateur facultatif, désinstallation propre,
documentation utilisateur.

---

## Critères d'acceptation de la V1.0

1. Créer plusieurs containers indépendants.
2. Les placer librement et les faire se chevaucher.
3. Modifier leur ordre de superposition.
4. Minimiser un container sans déplacer les autres.
5. Restaurer sa taille précédente.
6. Afficher correctement un titre contenant des emojis.
7. Modifier sa couleur et son opacité indépendamment des autres containers.
8. Déposer un raccourci Windows dans un container.
9. Lancer l'application associée.
10. Transférer un élément vers un autre container.
11. Redémarrer NEST et retrouver la configuration.
12. Utiliser Win + D sans comportement anormal.
13. Ouvrir une application sans que les containers la recouvrent.
14. Déconnecter un écran sans perdre l'accès à un container.
15. Désinstaller NEST sans perdre les fichiers ou raccourcis originaux.
16. **GRID** : choisir une grille de 1 × 1 à 8 × 8 par container via le sélecteur
    (souris et clavier), avec prévisualisation au survol et annulation sans effet.
17. **GRID** : en Auto Resize, le container épouse la grille ; en Fixed Size, il garde
    sa taille et défile si nécessaire, sans icônes sous la taille minimale.
18. **GRID** : réduire une grille ne supprime ni ne perd aucun élément ; l'ordre est
    conservé et l'excédent reste accessible par défilement.
19. **GRID** : la grille ne modifie ni la position, ni le Z-order, ni le verrouillage,
    ni la minimisation ; elle est restaurée à l'identique après déploiement.

## Tests d'acceptation GRID (V0.2)

| Test | Automatisé (`cargo test`) | Manuel (UI) |
|---|---|---|
| Les 64 combinaisons de dimensions | ✅ | ⬜ |
| Sélection minimale 1 × 1 et maximale 8 × 8 | ✅ | ⬜ |
| Dimensions invalides refusées (0, 9, 255) | ✅ | — |
| Survol sans validation / sortie de la matrice | ✅ | ⬜ |
| Annulation (Échap, fermeture) | ✅ | ⬜ |
| Validation (clic, Entrée) | ✅ | ⬜ |
| Navigation clavier bornée | ✅ | ⬜ |
| Calcul des dimensions automatiques | ✅ | ⬜ |
| Indépendance des grilles entre containers | ✅ | ⬜ |
| Minimisation / restauration avec grille | ✅ | ⬜ |
| Facteurs DPI (100, 125, 150, 200 %) | ✅ | ⬜ |
| Non-régression V0.1 | ✅ (sonde runtime) | ⬜ |
| Déplacement / échange / excédent avec de vrais éléments | ✅ (modèle) | V0.3 |
