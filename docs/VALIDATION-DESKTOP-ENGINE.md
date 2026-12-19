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

## Tests manuels restants

- [ ] Explorer.exe comme shell (Windows standard) : calque ancré, Win+D, redémarrage
      d'Explorer.
- [ ] Win+D / « Afficher le bureau » sous WinRust (demande une action clavier).
- [ ] Glisser une icône du calque vers un container, vers un dossier de Rust Explorer,
      vers Word ; déposer un fichier sur le calque.
- [ ] Menus du calque à la souris ; double-clic sur la Corbeille.
- [ ] Vraie boîte « Enregistrer sous » de Word avec le calque actif.
- [ ] Deux écrans ; changement de fond d'écran pendant que le calque est actif.
- [ ] Narrateur sur le calque.
