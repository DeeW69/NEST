# Validation — Container = organisation visuelle (D16)

Date : 18/12/2026. Décision d'architecture : [ARCHITECTURE.md](ARCHITECTURE.md), D16.

## Diagnostic

| Hypothèse | Constat | Source |
|---|---|---|
| L'appartenance à un container cache l'élément | **Non.** `__PROJETS` est dans le container Coding et reste visible dans `Desktop` | `containers.json`, liste de `Desktop` |
| Éléments déplacés hors du bureau | **Oui, cause réelle.** 29 éléments (12 dossiers, 17 fichiers) sont dans `Documents\Sauvegarde-Du-Bureau`, dossier créé le 18/12 à 08:52:57 ; glisser de 30 éléments depuis un gestionnaire de fichiers à 08:53 dans le journal de NEST | horodatages, `nest.log` |
| Attributs Hidden / System | Aucun, sauf les `desktop.ini` habituels | attributs des fichiers |
| Filtre de Rust Explorer | Aucun filtre lié à NEST : le bureau WinRust (`rs-shell`, `rust-explorer --desktop`) affiche le contenu réel de `Desktop` (`__PROJETS` + Corbeille dans `desktop-icons.txt`). Seul réglage : masquer **toutes** les icônes | configuration WinRust, chaînes du binaire |
| Filtre de NEST | Aucun : NEST n'agit sur aucun rendu de bureau ni aucun attribut | code |
| Références vers des chemins externes | Les 17 éléments de la configuration pointent vers `Desktop` ou `Public\Desktop` ; 16 n'existent plus à ces chemins | `containers.json` |
| Glisser-déposer | Déposer dans un container **ajoute une référence**, ne déplace rien. Le glisser de 08:53 est passé au-dessus de NEST sans y être déposé | code, `nest.log` |
| NEST a déplacé les fichiers | **Non.** Aucun code de NEST ne déplace un dossier ; pas de `organize-journal.log`, pas de `shortcuts\`. Le nom `Sauvegarde-Du-Bureau` n'apparaît ni dans NEST ni dans les binaires WinRust : déplacement fait à la main, par un logiciel non identifié | code, données, binaires |

## Modifications

- `src/shell/desktop_filter.rs` (nouveau) : publication de
  `%LOCALAPPDATA%\NEST\desktop-filter.txt` (après chaque enregistrement et au
  démarrage, vidée à la fermeture, PID de NEST inclus, écriture atomique seulement si
  le contenu change).
- `src/app/mod.rs` : appels de publication ; `src/app/automation.rs` : commande
  `desktop-filter`.
- `src/shell/item_menu.rs` : « Ranger dans NEST (retirer du bureau)… » retiré ;
  « Restaurer sur le bureau » conservé pour les raccourcis déjà rangés.
- Documentation : ARCHITECTURE (D16), README, PERSISTENCE, CHANGELOG.

## Tests (instance isolée, faux bureau `NEST_DESKTOP_DIR` dans `%TEMP%`)

| Test | Résultat | Comment |
|---|---|---|
| T01 Dossier physique sur le bureau | ✅ | créé par PowerShell |
| T02 Ajout à un container | ✅ | `add` |
| T03 Chemin physique identique | ✅ | même chemin, même identifiant de fichier NTFS |
| T04 Icône libre retirée du bureau | ⚠️ côté NEST seulement | le chemin figure dans `desktop-filter.txt`, aucun attribut Hidden/System. **Le bureau WinRust ne lit pas ce fichier** : l'icône libre reste affichée tant que WinRust n'est pas adapté |
| T05 Présent dans le container | ✅ | `list` |
| T06 Visible dans Rust Explorer | ✅ | fenêtre `rust-explorer.exe` ouverte sur le faux bureau, capture : `__JEUX` affiché |
| T07 Visible dans PowerShell | ✅ | `Get-ChildItem` et `cmd /c dir` |
| T08 Visible dans « Enregistrer sous » de Word | ⚠️ indirect | énumération Shell (`Shell.Application.NameSpace`) du dossier, celle des boîtes de dialogue standard ; la vraie boîte de Word reste à tester à la main |
| T09 DOCX réellement enregistré | ✅ | Word (instance invisible séparée), `SaveAs2` → fichier de 13 Ko |
| T10 Retrait du container | ✅ | référence supprimée ; dossier, DOCX et fichier existant intacts, même identifiant |
| T11 Icône réapparaît | ⚠️ côté NEST seulement | le chemin quitte `desktop-filter.txt` (même réserve que T04) |
| T12 Déplacement entre containers | ✅ | seule l'appartenance change : arborescence et identifiant identiques, chemin toujours dans le filtre |
| T13 Redémarrage et persistance | ✅ | élément retrouvé dans le bon container ; filtre vidé pendant l'arrêt, republié au démarrage avec le nouveau PID ; dossier accessible NEST arrêté |
| T14 Ni doublon ni perte | ✅ | une seule référence ; 3 entrées attendues sur le faux bureau, contenu intact |
| T15 Non-régression | ✅ | `cargo fmt --check`, `cargo clippy -D warnings`, **135 tests** (132 + 3), sonde d'interface 0 échec |

## Restauration proposée (non effectuée)

29 éléments de `Documents\Sauvegarde-Du-Bureau`, aucun conflit de nom à l'arrivée :

- 16 référencés par NEST : leur chemin d'origine est connu (13 dans `Desktop`, 3
  raccourcis dans `Public\Desktop` : Steam, BlueStacks Manager, Proton VPN, ce qui
  demande les droits administrateur). Une fois revenus, ces références redeviennent
  valides sans rattachement ;
- 13 non référencés (ELO, Sauvegarde LDLC, `__APP_Sport`, `__BluePrint`, `__ISO`,
  `__PRIVEE`, `__REPOS-TEST`, Blender, Brave, Diagnostic_BSOD.zip, EShare, Telegram,
  WizTree) : origine supposée `Desktop`.

Rien n'est déplacé sans accord explicite. Avec le bureau WinRust actuel, les éléments
restaurés apparaîtront **à la fois** comme icônes libres et dans leurs containers.

## Tests manuels restants

- [ ] Vraie boîte « Enregistrer sous » de Word, Excel et Bloc-notes sur un dossier du
      bureau rangé dans un container.
- [ ] Bureau WinRust filtrant `desktop-filter.txt` (après adaptation de WinRust) :
      T04 et T11 sur le vrai bureau.
- [ ] Restauration réelle des 29 éléments, après accord.
