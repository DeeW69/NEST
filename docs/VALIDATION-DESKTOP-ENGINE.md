# Validation — moteur de bureau autonome (D17)

Date : 19/12/2026. Poste : Windows 11 (26300), 1920×1200 à 125 %, un écran, shell
**WinRust** (`rs-shell` + `rust-explorer --desktop`). Toutes les validations sur des
instances isolées (données et faux bureau dans `%TEMP%`, `NEST_DESKTOP_DIR`) ; l'instance
NEST de l'utilisateur et ses fichiers n'ont pas été touchés.

## Faisabilité (lot 1)

| Essai | Résultat |
|---|---|
| `examples/eb_probe.rs` : vue de dossier Windows hébergée + `IFolderFilter` | Filtre appliqué (2 éléments masqués sur 5, fichiers intacts). `SetWatermark` : `E_NOTIMPL` ; fond blanc opaque, texte noir malgré `VPCF_TEXT` → rejetée comme bureau |
| Moteur NEST (calque Direct2D) | Fond d'écran de Windows rendu fidèlement, icônes et libellés lisibles (capture) |
| Explorer.exe | **Non testé** : le poste tourne sous WinRust ; le démarrer comme shell aurait perturbé la session |

## Comportement (lots 3 et 4)

| Test | Résultat | Détail |
|---|---|---|
| L01 Élément rangé absent des icônes libres | ✅ | `__JEUX` dans un container : absent du calque ; Corbeille, dossiers et fichiers présents |
| Retrait du container | ✅ | `__JEUX` réapparaît aussitôt, sans opération disque |
| Changement fait hors de NEST | ✅ | dossier créé par PowerShell affiché sans action |
| L02 Empilement | ✅ | calque juste au-dessus du bureau WinRust (`Progman` de `rust-explorer`), sous les containers des deux instances |
| L03 Accessibilité | ✅ | `uia_probe` : un élément de liste UIA par icône (nom, position) |
| L05 Redémarrage du shell | ✅ (simulé) | `TaskbarCreated` envoyé à l'instance de test seule : calque toujours ancré |
| L06 Arrêt de NEST | ✅ | plus aucune fenêtre du calque ; `desktop-filter.txt` vidé |
| L07 Redémarrage de NEST | ✅ | préférence relue : calque rétabli, éléments rangés toujours masqués |
| L08–L09 Arrêt brutal (`Stop-Process -Force`) | ✅ | fenêtres du calque disparues avec le processus ; bureau du shell à nouveau visible |
| L10 Fichiers | ✅ | mêmes noms, mêmes attributs ; aucun Hidden / System ajouté |
| L11 Registre | ✅ | réglages Explorer, icônes du bureau et fond d'écran identiques (empreinte avant / après) |
| L12 PowerShell | ✅ | voit tous les éléments, y compris ceux rangés |
| L13 Désinstallation (dossier de données supprimé) | ✅ | aucune trace ailleurs, rien à restaurer |
| Visibilité Rust Explorer | ✅ (session précédente) | fichiers inchangés par NEST ; contenu affiché par Rust Explorer (capture du 18/12) |

## Performances (1920×1200, un écran)

| Mesure | Résultat |
|---|---|
| Activation du calque | 110 à 190 ms (énumération, fond d'écran décodé, premier rendu) |
| Rendu complet | ~29 ms par actualisation, aller-retour d'automatisation compris |
| CPU au repos, calque actif | **0 ms** sur 5 s |
| Mémoire, calque actif | ensemble de travail +33 à +36 Mo, privée +21 à +25 Mo (fond composé + image de l'écran + icônes) |
| 21 cycles activation / désactivation | descripteurs 354 → 354, GDI 65 → 65, USER 12 → 12 ; mémoire libérée à l'arrêt ; threads 16 → 20 (pool système, pas de hausse à chaque cycle) |
| Calque désactivé (`tests/measure.ps1`, 10 cycles) | démarrage 39 ms, CPU au repos 0 ms, GDI 33 → 33, exe 884 Ko |

## Non-régression

- `cargo fmt --check`, `cargo clippy --all-targets -D warnings` : OK.
- `cargo test` : **144 tests** (135 + 9 nouveaux : fournisseur, disposition, fond).
- T01–T14 de [VALIDATION-DESKTOP.md](VALIDATION-DESKTOP.md) (calque désactivé) : tous
  réussis, dont un DOCX réellement enregistré par Word.
- Sonde d'interface (`examples/probe.rs`) : 0 échec.

## Stabilisation (19/12/2026) : icônes libres, clavier, multi-écran

Même poste, même méthode : instance isolée, faux bureau dans `%TEMP%`, pilotée par le
canal d'automatisation (`layer-ctl …`, `to-desktop …`). Ces commandes appellent la
logique du calque directement ; elles ne manipulent ni la souris ni le clavier de
l'utilisateur. Les dépôts OLE (M29, M30) passent par la vraie cible de dépôt du
calque avec un vrai objet de données du shell.

| Test | Résultat | Détail |
|---|---|---|
| M01 Écrans détectés | ✅ | `\\.\DISPLAY1` 1920×1200, zone de travail 1920×1148, 120 dpi |
| M02 Placement automatique | ✅ | en colonnes depuis le coin de la zone de travail |
| M03 Déplacement aligné | ✅ | cible (605, 435) → cellule (593, 485) |
| M04 Position enregistrée | ✅ | `desktop-layout.json` dans le dossier de données : écran + DIP (474,4 ; 388) ; rien dans le dossier Bureau |
| M05 Collision sur la grille | ✅ | l'icône posée sur une cellule occupée prend la cellule libre voisine |
| M06 Positionnement libre | ✅ | grille désactivée : (777, 333) au pixel près |
| M07 Position hors écran | ✅ | (99999, 99999) ramenée dans la zone de travail |
| M08 Persistance | ✅ | positions et réglage de grille retrouvés après redémarrage |
| M09 Réactiver la grille | ✅ | l'icône libre s'aligne |
| M10–M12 Clic, Ctrl+clic | ✅ | sélection simple, ajout, retrait |
| M13–M14 Ctrl+A, Échap | ✅ | 7 / 7 sélectionnées, puis 0 |
| M15 Lasso | ✅ | 2 icônes dans le rectangle |
| M16–M18 Flèches | ✅ | bas : icône suivante ; Maj+bas : extension ; droite sans voisin : focus inchangé |
| M19 Réorganiser | ✅ | positions effacées |
| M20 Renommer (logique de F2) | ✅ | fichier renommé sur le disque, la position suit |
| M21 Renommer vers un nom existant | ✅ | refusé (« existe déjà »), aucun fichier écrasé |
| M22 Nouvel élément déposé | ✅ | apparaît près du point de dépôt (1181, 485 pour 1200, 500) |
| M23 Container → bureau NEST | ✅ | retiré du container, posé au point (1475, 245 pour 1500, 300), dossier inchangé |
| M24 Empreinte du fond d'écran | ✅ | sans changement : aucune recomposition |
| M25 UIA | ✅ | 8 éléments de liste, focalisables |
| M26 Temps de rendu | ✅ | 7 à 12 ms par écran redessiné (mesuré dans le moteur) |
| M27 Disque | ✅ | seules différences : le renommage demandé (M20) et les éléments créés par le test |
| M28 Arrêt | ✅ | instance terminée proprement |
| M29 Glisser une icône sur le calque (dépôt OLE réel) | ✅ | effet NONE, icône repositionnée (5 → 397), fichier intact |
| M30 Fichier externe déposé (dépôt OLE réel) | ✅ | confié au dossier Bureau : copie (effet COPY), source intacte, icône au point de dépôt |

Tests unitaires du placement (`desktop::placement`, écrans synthétiques) : colonnes,
DIP restitués à 125 %, grille sans partage de cellule, position libre ramenée dans la
zone de travail, coordonnées négatives et DPI mixtes (écran à 150 % à gauche du
principal), écran absent puis revenu (position conservée), changement d'écran
principal, débordement (toutes les icônes restent à l'écran), dépôt à cheval sur
deux écrans, lasso et voisins clavier, format JSON.

### Performances comparées à `5b5d03f` (même script, 20 cycles)

| Mesure | `5b5d03f` | Stabilisation |
|---|---|---|
| Démarrage (calque inactif) : mémoire / descripteurs / GDI / threads | 36,0 Mo / 247 / 27 / 16 | 36,7 Mo / 247 / 27 / 18 |
| Activation (aller-retour) | 219 ms | 213 ms |
| Calque actif : mémoire / privée / descripteurs / GDI | 74,5 / 50,0 Mo / 387 / 67 | 74,7 / 51,4 Mo / 387 / 67 |
| CPU au repos, calque actif (10 s) | 0 ms | 0 ms |
| Actualisation complète (aller-retour) | 31 ms | 30 ms |
| Fichier créé hors de NEST → affiché | 177 ms | 171 ms |
| Après 21 cycles + 20 s : descripteurs / GDI / USER | 362 / 63 / 12 | 362 / 63 / 12 |
| Exécutable | 884 Ko | 981 Ko |

**Threads (16 → 20+).** Identifiés par `GetThreadDescription` et l'adresse de départ :
`main`, `nest-icons` (un de plus tant que le calque est actif : extraction des icônes
du calque), `nest-desktop-watch` (un, seulement calque actif), un fil `combase`
(COM), le reste sont des **workers du pool de threads de Windows** (`ntdll`), créés
par WIC, Direct2D / DirectWrite, le shell et COM. Ils ne sont pas créés par NEST et
se retirent seuls : après 10 cycles, 19 threads, puis 16 à +60 s et 15 à +120 s
d'inactivité. Aucune hausse par cycle, aucun fil NEST laissé après la désactivation.

### Non-régression (stabilisation)

- `cargo fmt --check`, `cargo clippy --all-targets -D warnings` : OK.
- `cargo test` : **155 tests** (144 + 11 du placement).
- L01–L13 (calque), T01–T14 (filtre, Word réel), automatisation, sonde : tous réussis.
- `tests/measure.ps1` (10 cycles, calque inactif) : démarrage 38,5 ms, CPU au repos
  0 ms, GDI 33 → 33.

## Tests manuels restants

Procédure détaillée : [TEST-DESKTOP-ENGINE.md](TEST-DESKTOP-ENGINE.md). Aucun de ces
points n'est déclaré validé.

- [ ] Explorer.exe (Windows standard) : ordre des fenêtres, Win+D, Alt+Tab, plein
      écran, redémarrage d'Explorer, verrouillage, veille, arrêt brutal, boîtes
      Ouvrir / Enregistrer (A1–A10). Recommandé dans une machine virtuelle.
- [ ] WinRust : Win+D, relance du bureau WinRust (B1–B4).
- [ ] Vraie souris : glisser une icône sur le calque, vers un container, vers un
      dossier, vers Word ; lasso ; container → calque ; menus (C, D).
- [ ] Vrai clavier : focus par clic, flèches, F2 avec la boîte de saisie, Maj+F10,
      Suppr sans effet, Alt+F4 sans effet (E).
- [ ] Narrateur (F).
- [ ] Deux écrans réels : DPI différents, coordonnées négatives, débranchement,
      changement d'écran principal (G).
- [ ] Changement de fond d'écran et diaporama réels (H).
