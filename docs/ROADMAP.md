# NEST — Feuille de route

**Your desktop. Your territory.**

Légende : ✅ fait et vérifié automatiquement · 🖐 test manuel en attente ·
🟡 partiel (voir note) · ⬜ à faire.

« Vérifié automatiquement » signifie : tests unitaires, ou instance NEST isolée pilotée
par le canal d'automatisation (événements injectés dans les gestionnaires internes de
NEST, objets de données OLE réels du Shell), sans simulation de la souris ni du
clavier. Un comportement qui dépend d'un geste réel reste 🖐 tant qu'il n'a pas été
effectué à la main.

## V0.1.0 — Foundation — commit `0188ab3`

✅ Projet Rust · ✅ intégration au bureau · ✅ fenêtres natives · ✅ création / suppression ·
✅ déplacement libre · ✅ redimensionnement · ✅ chevauchement · ✅ Z-order ·
✅ minimisation au titre · ✅ restauration · ✅ coexistence avec les applications (sonde).

Tests manuels : [VALIDATION-V0.1.md](VALIDATION-V0.1.md) (non considérés comme validés
tant qu'ils n'ont pas été réellement effectués).

## V0.2.0 — Functional Desktop Containers

Regroupe les anciennes étapes Customization (V0.2), Application Management (V0.3) et
Persistence (V0.4). Tests manuels : [VALIDATION-V0.2.md](VALIDATION-V0.2.md).

| Lot | Contenu | Commit | État |
|---|---|---|---|
| GRID (modèle) | `GridSize`, `GridConfig`, disposition, `Slots`, machine à états du sélecteur | `f8f6b74` | ✅ |
| 1 | Rendu Direct2D/DirectWrite par fenêtre en couches, barre de titre, ⚙ et minimiser | `25a468b` | ✅ 🖐 |
| 2 | Panneau de personnalisation (Général, Apparence, Disposition) | `85e1d7b` | ✅ 🖐 |
| 3 | Sélecteur GRID 8 × 8, prévisualisation, annulation | `6ff45cf` | ✅ 🖐 |
| 4 | Glisser-déposer OLE natif, glisser interne, ajout par boîte de dialogue | `2f4d117` | ✅ 🖐 |
| 5 | Icônes natives, lancement, menu d'élément | `346f92e` | ✅ 🖐 |
| 6 | Persistance fiable, puis mode Organisation | `86a900c` | ✅ 🖐 |
| 7 | Tests, optimisation, documentation | (ce lot) | ✅ |

### Critères d'acceptation V0.2.0

| # | Critère | Automatique | Manuel |
|---|---|---|---|
| 1 | Créer un container | ✅ tests du modèle ; containers créés sur instance isolée | 🖐 menu de notification |
| 2 | Ouvrir ses paramètres via la roue dentée | ✅ hit-test du bouton (tests unitaires) + ouverture du panneau | 🖐 clic réel |
| 3 | Modifier son titre et ses emojis | ✅ saisie dans le contrôle, rendu emoji couleur capturé | 🖐 Win + . |
| 4 | Modifier sa couleur | ✅ HEX appliqué en direct, Annuler restaure | 🖐 sélecteur Windows |
| 5 | Modifier son opacité | ✅ curseur → rendu (texte et icônes opaques) | 🖐 |
| 6 | Grille 3 × 4 via le sélecteur 8 × 8 | ✅ survol, clic, Entrée, Échap, perte de focus | 🖐 souris |
| 7 | Glisser une application depuis le bureau | ✅ dépôt OLE réel d'un objet de données du Shell | 🖐 glisser depuis rs-desktop |
| 8 | Glisser un dossier depuis le bureau | ✅ idem (dossier, `.lnk`, « Ce PC ») | 🖐 |
| 9 | Afficher leurs véritables icônes | ✅ exe, `.lnk` à icône personnalisée, dossier, « Ce PC » | 🖐 |
| 10 | Lancer les éléments | ✅ exécutable témoin : dossier de travail et arguments du `.lnk` | 🖐 double-clic |
| 11 | Déplacer un élément entre deux containers | ✅ glisser interne et menu « Déplacer vers » | 🖐 |
| 12 | Minimiser et restaurer un container | ✅ sonde runtime | 🖐 |
| 13 | Redémarrer NEST sans perdre sa configuration | ✅ redémarrage, fichier corrompu, `.bak` | 🖐 sur la vraie configuration |
| 14 | Ne pas perturber le shell alternatif | ✅ sonde (applications au-dessus, bureau dessous, pas de vol de focus) | 🖐 usage quotidien |

### Performances mesurées (V0.2.0, build Release, instance isolée)

| Mesure | V0.1.0 | V0.2.0 |
|---|---|---|
| Exécutable | 284 Ko | 599 Ko (`opt-level = "s"` ; 776 Ko en `opt-level = 3`) |
| Démarrage jusqu'à « NEST ready » | 18 ms | 27 ms |
| Initialisation Direct2D (une fois, avant la 1ʳᵉ image) | — | ~0,2–0,3 s, hors démarrage |
| Mémoire : working set / octets privés | 12 Mo / — | ~38 Mo / ~16–17 Mo |
| CPU au repos (10 s) | 0 | 0 ms |
| 30 rendus consécutifs d'un container | — | 250 ms CPU au total |

L'augmentation du working set vient des DLL partagées chargées par Direct2D (rendu
logiciel WARP) et par les API du Shell (icônes, glisser-déposer) ; la mémoire privée
reste ~16 Mo. Aucun artifice de réduction du working set n'est utilisé.

## V0.3.0 — Stabilisation Windows 11

Release portable validée avec Explorer dans une VM Windows 11 et avec un shell tiers
sur N30N. La campagne T00–T44 et les tests Office T45/T46 sont documentés dans le
[bilan de stabilisation](VALIDATION-STABILISATION.md). Le bureau NEST reste
expérimental et désactivé par défaut.

Restent à traiter dans les versions suivantes : import / export de configuration,
démarrage automatique facultatif, essais Windows 10, plusieurs écrans réels et
configurations de barre des tâches non couvertes par la campagne.

## V1.0.0 — Première version majeure

Exécutable portable, installateur facultatif, désinstallation propre et
documentation utilisateur complète.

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
