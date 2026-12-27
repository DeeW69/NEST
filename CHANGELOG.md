# Changelog

Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/),
versionnement [SemVer](https://semver.org/lang/fr/).

## [Non publié]

## [0.3.0] — 2026-12-27 — Stabilisation Windows 11

### Corrigé
- Un clic sur un élément de container lui donne désormais le focus clavier :
  flèches, Entrée et touche Menu fonctionnent sans modifier l’ordre des fenêtres.
  Le cadre de focus disparaît quand la case est vidée par un glisser.

### Validé
- Sur Windows 11 avec Explorer : campagne de stabilisation T00–T44, 46 réussites,
  2 tests Office reportés, aucun échec. Gestes réels, Win+D, Alt+Tab, veille,
  redémarrage, arrêts normal et brutal, bureau NEST et intégrité des fichiers.
- Sur Windows 11 avec un shell tiers : T45/T46 réussis avec Word et Excel.
  Les boîtes « Enregistrer sous » retrouvent un dossier du Bureau rangé dans
  NEST ; les documents restent lisibles après l’arrêt de NEST.
- Détails et limites : [bilan de stabilisation](docs/VALIDATION-STABILISATION.md).

## [0.3.0-alpha.1] — 2026-12-27 — Préversion

### Ajouté
- **Design system** (`render/design/`) : tokens, palettes, typographie, échelle DPI,
  `Painter` partagé et composants (bouton, interrupteur, curseur, champ, sélecteur de
  couleur, navigation, segmenté). Voir `docs/DESIGN_SYSTEM.md`.
- **Adaptive Theme Engine** : modes Système (défaut, lecture seule de
  `AppsUseLightTheme`), Clair, Sombre ; contraste élevé prioritaire ; détection par
  `WM_SETTINGCHANGE` / `WM_SYSCOLORCHANGE` sans scrutation ; préférence enregistrée ;
  choix dans la zone de notification.
- **Nouvelle fenêtre de paramètres** : cadre personnalisé (coins arrondis, ombre
  native, redimensionnable, DPI), navigation latérale Général / Apparence /
  Disposition / Comportement, sélecteur de couleur HSV + palettes + HEX + RVB,
  curseurs avec valeur affichée, interrupteurs, grille 8 × 8 intégrée, aperçu du
  titre, thème clair et sombre, navigation clavier complète. Vérifiée par
  automatisation sur instance isolée (sections, couleurs, curseurs, grille, clavier,
  Annuler / Terminé / Réinitialiser, changement de thème simulé) ; usage réel à la
  souris et au clavier, saisie Win + . et changement de DPI réel en attente de test
  manuel.

- **Accessibilité UI Automation** des contrôles dessinés (boutons, interrupteurs,
  curseurs, sections, options, grille, sélecteur de couleur) avec noms, types,
  états, bornes et actions ; champs natifs nommés ; événements de focus. Vérifiée
  par un client UIA dans un autre processus ; essai avec le Narrateur en attente
  de test manuel.
- État Disabled : « Réinitialiser » grisé quand il n'y a rien à rétablir.
- **Sélecteur GRID clair et sombre** : couleurs du thème, tailles et ombre issues
  des tokens, accessibilité UIA (valeur « 5 × 4 » modifiable). Placement au bord
  de l'écran revu : retournement au-dessus / à gauche, moniteur du point
  d'ancrage, création directe au DPI de ce moniteur. Vérifié aux quatre coins de
  l'écran et en rendu hors écran à 96, 120, 144 et 192 DPI ; configuration
  multi-écrans à DPI mixtes en attente de test manuel.
- **Boîtes de dialogue NEST** (`ui/dialog.rs`) : confirmation, suppression de
  container (bouton Danger, focus initial sur Annuler), information, erreur et
  saisie (renommer) dessinées avec le design system, clair / sombre / contraste
  élevé, rafraîchies en direct au changement de thème, navigation clavier
  (Tab, flèches, Entrée, Échap, Espace), accessibilité UIA. Vérifiées par
  automatisation sur instance isolée (captures, clavier, clic, saisie Unicode,
  fenêtre propriétaire désactivée pendant la boîte modale) ; usage réel à la souris
  en attente de test manuel.
- Menus contextuels et menu de la zone de notification au thème de l'interface
  (API uxtheme non documentée mais stable depuis Windows 10 1903, sans effet sur
  les réglages système ; menus natifs conservés sinon). Infobulles des boutons
  des containers au thème sombre via `SetWindowTheme`.

- **Intégration au système de fichiers** : identité de chaque original (identifiant
  de fichier NTFS / ReFS) pour le retrouver après un renommage ou un déplacement fait
  hors de NEST sur le même volume, sans surveiller de dossier ni garder de handle.
  Éléments introuvables signalés (icône estompée, pastille « ! ») ; « Indiquer le
  nouvel emplacement… » rattache l'élément et propose les autres éléments
  introuvables du même dossier. Nouvelles actions : « Copier le chemin », « Nouveau
  dossier… » (vrai dossier, jamais par-dessus un existant), « Renommer sur le
  disque… » (sans écrasement), « Supprimer du disque… » (Corbeille, distinct de
  « Retirer du container »). Anciennes configurations chargées sans migration
  destructive. Voir `docs/ARCHITECTURE.md` (D15) et `docs/VALIDATION-FS.md`.
- **Filtre du bureau** : `%LOCALAPPDATA%\NEST\desktop-filter.txt` liste les éléments
  du bureau (utilisateur et public) affichés dans un container, pour que le programme
  qui dessine le bureau les retire des icônes libres. Écrit seulement s'il change,
  vidé quand NEST quitte, avec le PID de NEST. Voir `docs/ARCHITECTURE.md` (D16) et
  `docs/VALIDATION-DESKTOP.md`.
- **Bureau NEST (prototype, désactivé par défaut)** : moteur de bureau autonome qui
  dessine le fond d'écran de Windows et les icônes libres du bureau, sans celles
  rangées dans un container, juste au-dessus du bureau du shell (Explorer, WinRust ou
  autre) et sous les containers. Aucun changement du shell, des fichiers ni du
  registre ; arrêt ou crash de NEST : le bureau du shell réapparaît, complet. Suit les
  changements des dossiers Bureau, du fond d'écran et des écrans ; glisser vers un
  container ou une application ; dépôt confié au dossier Bureau ; accessibilité UIA.
  Étude et matrice : `docs/DESKTOP-ENGINE.md` ; validation :
  `docs/VALIDATION-DESKTOP-ENGINE.md` (D17).
- **Bureau NEST — stabilisation** (toujours désactivé par défaut) :
  - icônes libres : déplacement à la souris, alignement facultatif sur la grille,
    « Réorganiser les icônes », positions enregistrées par écran (nom de
    périphérique + DIP) dans `desktop-layout.json` ;
  - sélection simple et multiple (Ctrl+clic), lasso, Ctrl+A, Échap, navigation aux
    flèches, Entrée, F2 (renommage sur le disque, jamais par-dessus un nom
    existant), F5, Maj+F10 / touche Menu ; Suppr volontairement sans effet ;
  - glisser plusieurs icônes ; glisser sur le calque ne fait que repositionner ;
    un élément de container relâché sur le calque quitte le container et apparaît
    au point de relâchement ; un fichier déposé depuis ailleurs apparaît au point
    de dépôt ;
  - menus adaptés à la sélection ; menu du fond avec la grille et la
    réorganisation ;
  - multi-écran : icônes sur tous les écrans, DPI propre à chaque écran,
    coordonnées négatives ; écran débranché : icônes replacées sur les écrans
    présents sans perdre leur position, qui revient avec l'écran ;
  - fond d'écran : empreinte peu coûteuse vérifiée aux changements de premier plan
    et au réveil (diaporamas) ; étude des fonds animés et du rendu transparent
    (non retenus) dans `docs/DESKTOP-ENGINE.md` ;
  - redessin limité aux écrans concernés ; temps du dernier rendu mesuré.
  - Procédure de test manuel : `docs/TEST-DESKTOP-ENGINE.md`.
### Modifié
- `desktop-filter.txt` devient une interface facultative pour un dessinateur de bureau
  tiers ; rien n'en dépend.
- « Ranger dans NEST (retirer du bureau)… » n'est plus proposé : un container ne
  déplace jamais de fichier (D16). Les raccourcis déjà rangés restent restaurables.
- Toutes les `MessageBox` Windows et l'ancienne invite de saisie sont remplacées
  par les boîtes de dialogue NEST.
- L'ancien panneau à contrôles natifs est remplacé par la nouvelle fenêtre.
- Le libellé « Système » du sélecteur de thème n'est plus serré (taille réduite
  automatiquement quand un libellé ne tient pas).

### Qualité
- Code mort du design system retiré (composant d'infobulle dessinée, variante de
  bouton et utilitaires inutilisés) ; les infobulles restent natives.
- Commande de test `panel-shot-dpi` (rendu hors écran des paramètres à 96 – 192 DPI)
  et script `tests\measure.ps1` (démarrage, CPU au repos, mémoire, handles, GDI/USER,
  boucle de fuites). Résultats dans `docs/VALIDATION-UI.md`.

### Projet
- Intégration continue GitHub Actions (runner Windows) : `cargo fmt`, `clippy`
  `-D warnings`, `cargo test` et build Release, avec `--locked`. Les validations
  interactives restent manuelles.
- `CONTRIBUTING.md`, `SECURITY.md`, `.gitignore` adapté à Rust et Windows, README
  complété (objectifs, architecture, prérequis, tests, limitations).

### Corrigé
- Un dossier déplacé hors de NEST restait affiché comme valide ; l'ouvrir ou
  l'enregistrer depuis une autre application échouait sans explication.
- Boutons ⚙ et minimiser sans effet au clic réel : le hit-test des boutons relisait
  l'état de l'application alors qu'il était déjà emprunté et retombait sur « zone de
  grille ». Le survol des boutons et le double-clic sur le titre d'un container
  verrouillé étaient touchés aussi. Les tests d'automatisation appelaient les
  actions directement et ne passaient pas par ce chemin. Correction vérifiée en
  envoyant de vrais messages `WM_LBUTTONDOWN` / `WM_LBUTTONUP` à une instance de test
  isolée ; clic réel à la souris en attente de confirmation manuelle.

## [0.2.0] — 2026-12-17 — Functional Desktop Containers

### Ajouté
- **Lot 1 — Rendu et barre de titre** : rendu Direct2D/DirectWrite logiciel présenté par
  `UpdateLayeredWindow` (transparence native, opacité du fond indépendante du texte,
  emojis couleur, coins arrondis, ombre, bordure) ; boutons ⚙ et minimiser/déployer
  avec survol, appui, infobulles et zones de clic adaptées au DPI ; ⚙ accessible en
  mode minimisé ; « Paramètres… » et « Grille… » dans le menu contextuel ; rendu
  événementiel coalescé (`WM_NEST_RENDER`).
- **Lot 2 — Panneau de personnalisation** (une fenêtre par container, focus pris
  temporairement pour la saisie et Win + .) :
  - Général : titre avec emoji, afficher le titre, verrouiller ;
  - Apparence : couleurs fond/titre/texte/bordure (sélecteur Windows + saisie HEX ou
    RGB), opacité, épaisseur de bordure, rayon, ombre ;
  - Disposition : bouton GRID, Auto Resize / Fixed Size, taille d'icônes 24–96,
    espacements horizontal/vertical, marges, affichage des noms ;
  - application en temps réel ; Fermer, Annuler (restaure l'état d'ouverture),
    Réinitialiser (apparence et disposition par défaut, grille conservée) ;
  - navigation clavier (Tab, Entrée, Échap), adaptation au changement de DPI.
- **Lot 3 — Sélecteur GRID** : popup Direct2D 8 × 8 (menu contextuel « Grille… » ou
  bouton GRID du panneau) ; le survol prévisualise la grille sur le container en temps
  réel ; clic ou Entrée valide ; Échap, clic à l'extérieur ou fermeture annulent et
  restaurent grille et taille d'origine ; flèches au clavier ; taille actuelle
  indiquée ; adapté au DPI. Les exceptions `dead_code` « TODO(V0.2 UI) » sont retirées.
- **Lot 4 — Glisser-déposer** (`docs/DRAGDROP.md`) : cible OLE native par container
  (Shell IDList Array via `SHCreateShellItemArrayFromDataObject`, CF_HDROP en secours,
  journal des formats offerts) ; effet LINK/COPY, jamais MOVE (la source ne déplace
  ni ne supprime rien) ; doublons ignorés ; retour visuel (container, cellule,
  autorisé/refusé) ; déploiement temporaire d'un container minimisé après 700 ms de
  survol ; glisser interne avec capture : déplacer, échanger, multi-sélection
  (Ctrl+clic), transfert entre containers, cases vides conservées ; ajout manuel par
  `IFileOpenDialog` (fichiers/applications ou dossiers, multi-sélection, `.lnk` non
  résolus). Analyse statique de rs-desktop : glisser par `SHDoDragDrop` + PIDL.
- **Lot 5 — Icônes et lancement** :
  - icônes natives par `IShellItemImageFactory` (applications, icônes personnalisées
    des `.lnk`, dossiers, types de fichiers, éléments virtuels comme « Ce PC ») ;
  - thread de travail STA, cache par (chemin, taille), une notification par lot ;
    icône dessinée de secours ; alpha normalisé (prémultiplié) ;
  - double-clic : `ShellExecuteExW` (verbe par défaut ; un programme démarre dans son
    dossier ; un `.lnk` garde ses arguments et son dossier ; PIDL pour les éléments
    virtuels) ; une cible introuvable est signalée, jamais retirée automatiquement ;
  - menu d'élément : Ouvrir (multi-sélection), Ouvrir l'emplacement
    (`SHOpenFolderAndSelectItems`), Renommer dans NEST (fenêtre de saisie ; vide =
    nom d'origine), Déplacer vers un autre container, Retirer du container (l'original
    n'est jamais touché), Propriétés (feuille du Shell) ;
  - libellés sur deux lignes.
- **Lot 6 — Persistance et mode Organisation** (`docs/PERSISTENCE.md`) :
  - `containers.json` versionné (containers, positions, tailles, titres, couleurs,
    opacité, GRID, réglages graphiques, éléments, cases, minimisé, verrouillé, ordre
    Z) ; écriture atomique (`.tmp` + renommage), `.bak`, sauvegardes de session (5) ;
    fichier corrompu mis de côté et récupération sur la dernière sauvegarde lisible ;
    sauvegarde différée (800 ms), à la fermeture et en fin de session Windows ;
  - mode Organisation, réservé aux raccourcis `.lnk`/`.url` du bureau de
    l'utilisateur, avec confirmation explicite à chaque fois : déplacement journalisé
    vers `shortcuts\`, annulé si la configuration ne peut pas l'enregistrer ; retour
    sur le bureau par « Restaurer sur le bureau », en retirant l'élément, en
    supprimant le container ou depuis la zone de notification ; réconciliation au
    démarrage (orphelins remis sur le bureau). Jamais de remplacement de fichier.
- **Lot 7 — Tests et optimisation** :
  - première image Direct2D différée à la boucle de messages : démarrage jusqu'à
    « NEST ready » en 27 ms (l'initialisation unique de Direct2D/WARP, ~0,2–0,3 s, ne
    retarde plus le démarrage) ;
  - `opt-level = "s"` : exécutable de 776 Ko à 599 Ko ;
  - code mort retiré, fonctions réservées aux tests en `#[cfg(test)]` : 0 avertissement
    de compilation, `clippy -D warnings` propre ;
  - `docs/VALIDATION-V0.2.md` (liste des tests manuels), ROADMAP (critères 1–14),
    ARCHITECTURE (décisions D10–D14), README.
- Canal d'automatisation local (`NEST_AUTOMATION=1`, `NEST_DATA_DIR`) pour des tests
  sans simulation souris/clavier : instance isolée, captures du rendu et du panneau.
- **GRID** — modèle de disposition interne par container (`docs/GRID.md`) :
  - `GridSize` / `GridConfig` : colonnes × lignes validées 1–8, Auto Resize / Fixed
    Size, taille d'icône (24–96), espacements, marges, affichage des noms ;
  - calcul de disposition DPI-aware, réduction des icônes bornée, défilement interne,
    lignes d'excédent ;
  - `Slots` : déplacer, échanger, cellules vides, transfert entre containers, aucun
    élément perdu à la réduction de la grille ;
  - `GridPicker` : sélecteur 8 × 8 (survol, clic, flèches, Entrée, Échap, annulation) ;
  - `Container::apply_grid` : la grille ne change jamais la position ; elle est conservée
    pendant la minimisation.
- 33 tests unitaires GRID (53 au total).
- `docs/ROADMAP.md` : feuille de route et critères d'acceptation, avec GRID.

### Vérifié automatiquement (instance isolée)
- Panneau : les trois onglets s'affichent ; titre, couleur, opacité et taille d'icône
  modifiés depuis les contrôles sont appliqués en direct au container ; Annuler
  restaure exactement l'état initial (titre, couleur, taille 448×432) ; Réinitialiser
  et Fermer fonctionnent.
- Sélecteur GRID : survol 6 × 2 appliqué en direct puis restauré en sortie de la
  matrice ; Échap et perte de focus restaurent 4 × 3 et 448 × 432 ; Entrée valide 5 × 5
  au clavier ; clic valide 2 × 5 ; grille 3 × 4 affichée correctement.

- Glisser-déposer : dépôt OLE réel (objets de données du Shell) d'une application,
  d'un dossier, d'un `.lnk` et de « Ce PC » (IDList seul) ; effet 0x4 (LINK) ;
  doublon ignoré ; déplacement, échange, multi-sélection et transfert entre
  containers ; déploiement temporaire puis repli d'un container minimisé.

- Icônes et lancement : icônes réelles de l'exe, du `.lnk` (icône personnalisée),
  d'un dossier, du Bloc-notes et de « Ce PC » ; fichier introuvable : icône de
  secours ; lancement d'un exe (dans son dossier) et d'un `.lnk` (arguments et dossier
  respectés) vérifié par un exécutable témoin sans fenêtre ; renommer, retirer
  (fichier source intact), déplacer vers un autre container.

- Persistance : redémarrage avec tout l'état conservé (titre, couleur, opacité, grille
  3 × 4 Fixed, éléments, case vide, nom personnalisé, minimisé, ordre Z) ; fichier
  corrompu mis de côté et `.bak` utilisé ; mode Organisation sur un faux bureau :
  ranger, lancer depuis le stockage, redémarrer, restaurer, supprimer le container
  (raccourci remis), orphelin remis sur le bureau, journal complet.

### En attente de test manuel (liste complète : `docs/VALIDATION-V0.2.md`)
- Clic réel sur ⚙, sélecteur de couleur Windows, panneau d'emojis Win + ., Tab/Échap.
- Mode Organisation sur le vrai bureau (avec sa confirmation).
- Double-clic réel, menu d'élément à la souris, fenêtre « Renommer », Propriétés,
  Ouvrir l'emplacement.
- Glisser réel à la souris depuis rs-desktop, l'Explorateur et entre containers ;
  boîte de dialogue d'ajout.

### Mesures (build Release, instance isolée)
| Mesure | V0.1.0 | V0.2.0 |
|---|---|---|
| Exécutable | 284 Ko | 599 Ko |
| Démarrage jusqu'à « NEST ready » | 18 ms | 27 ms (+ ~0,2–0,3 s d'initialisation Direct2D avant la 1ʳᵉ image) |
| Working set / octets privés | 12 Mo / — | ~38 Mo / ~16–17 Mo (DLL Direct2D/WARP et Shell partagées) |
| CPU au repos (10 s) | 0 | 0 ms |

87 tests unitaires, 0 échec ; sonde runtime `probe <pid>` : 0 échec.

### Non encore fait
- Import / export de configuration, démarrage automatique facultatif.

## [0.1.0] — 2026-12-17 — Foundation

### Ajouté
- Projet Rust (`windows` 0.58, `tracing`), build Release optimisé (LTO, strip).
- Containers en fenêtres natives HWND indépendantes : création, suppression (avec
  confirmation), duplication.
- Intégration au bureau : containers ancrés juste au-dessus de la fenêtre bureau,
  derrière toutes les applications ; absents de la barre des tâches et d'Alt+Tab ;
  jamais activés (ne volent pas le focus).
- Mode compatibilité (`HWND_BOTTOM`) quand aucune fenêtre bureau n'est trouvée.
- Gestion de Win+D par `SetWinEventHook` (premier plan) et du redémarrage du shell
  (`TaskbarCreated`).
- Déplacement libre au pixel près, redimensionnement par bords et coins (natifs),
  chevauchement, ordre de superposition entre containers (clic, menu).
- Minimisation au titre (bouton ou double-clic), restauration de la hauteur
  précédente ; verrouillage indépendant.
- Icône de notification et menu général ; menu contextuel par container.
- Repositionnement des containers inaccessibles après changement d'affichage ou
  sortie de veille.
- DPI per-monitor v2.
- Icône NEST générée en code (cadre + module), lisible en 16 px.
- Journal local `%LOCALAPPDATA%\NEST\logs\nest.log`, instance unique.
- Sonde de validation runtime `examples/probe.rs`.
- Documentation : `docs/ARCHITECTURE.md`, `docs/VALIDATION-V0.1.md`.

### Limites connues
- Rendu GDI provisoire : emojis monochromes, pas de transparence (Direct2D en V0.2).
- Pas de persistance : deux containers de démonstration à chaque lancement (V0.4).
- Pas encore de renommage ni de contenu (V0.2 / V0.3).
