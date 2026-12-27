# NEST — Architecture et décisions techniques

## Vue d'ensemble (V0.2.0)

```
src/
├── main.rs                 journalisation, instance unique, DPI per-monitor v2, données
├── storage.rs              containers.json versionné, écriture atomique, .bak, sauvegardes
├── app/
│   ├── mod.rs              état applicatif, fenêtre principale cachée, tray, menus, hook,
│   │                       sauvegarde différée, chargement et réconciliation
│   ├── view.rs             fenêtre ↔ container : rendu, survol, sélection, hit-test
│   ├── drag.rs             glisser interne (capture), retour visuel, déploiement temporaire
│   └── automation.rs       canal de test local (WM_COPYDATA, NEST_AUTOMATION=1 seulement)
├── container/
│   ├── model.rs            modèle pur d'un container (rect, minimisé, verrouillé, grille)
│   ├── style.rs            couleurs, opacité, bordure, rayon, ombre
│   ├── item.rs             élément : cible, type, nom affiché, organisé
│   ├── geometry.rs         barre de titre, boutons, hit-test (DPI)
│   ├── grid.rs             GRID : dimensions validées, calcul de disposition
│   ├── grid_picker.rs      GRID : machine à états et géométrie du sélecteur 8 × 8
│   ├── slots.rs            occupation des cellules (déplacer, échanger, cases vides)
│   ├── manager.rs          collection + ordre de superposition (pur, testé)
│   └── window.rs           HWND natif en couches : classe, entrées, minuteries
├── render/
│   ├── surface.rs          DIB 32 bits + D2D DCRenderTarget + UpdateLayeredWindow
│   └── draw.rs             container, cellules, icônes, libellés, sélecteur GRID
├── ui/
│   ├── settings.rs         panneau de personnalisation (contrôles Win32 natifs)
│   ├── picker.rs           popup du sélecteur GRID
│   └── prompt.rs           fenêtre de saisie « Renommer »
├── shell/
│   ├── dragdrop.rs         IDropTarget OLE, lecture IDList / CF_HDROP
│   ├── icons.rs            extraction d'icônes (thread STA, cache)
│   ├── launch.rs           ShellExecuteExW, emplacement, propriétés
│   ├── item_menu.rs        menu contextuel d'un élément
│   ├── dialogs.rs          IFileOpenDialog (ajout)
│   ├── desktop_filter.rs   liste publiée des éléments du bureau rangés dans un container
│   └── organize.rs         ancien mode Organisation (restauration seulement)
├── desktop/
│   ├── engine.rs           bureau NEST facultatif : calque par écran, rendu, sélection, clavier, glisser-déposer, UIA (D17)
│   ├── provider.rs         icônes libres : dossiers Bureau, icônes système, exclusion des rangés
│   ├── layout.rs           grille du bureau (cellules, DPI)
│   ├── placement.rs        positions libres / alignées par écran, repli d'un écran absent (logique pure)
│   ├── wallpaper.rs        fond d'écran de Windows composé par écran (WIC)
│   ├── reg.rs              lecture seule du registre (réglages Explorer)
│   ├── integration.rs      ancrage Z-order au bureau, mode compatibilité
│   └── monitors.rs         écrans, repositionnement des containers inaccessibles
└── system/
    ├── icon.rs             icône NEST générée en code
    └── tray.rs             icône de la zone de notification
examples/probe.rs           sonde de validation runtime (non intrusive, probe <pid>)
examples/nestctl.rs         client du canal d'automatisation
examples/launch_marker.rs   exécutable témoin sans fenêtre (tests de lancement)
tests/run-automation.ps1    instance isolée + commandes + captures PNG
```

Un seul thread UI, une seule boucle de messages, aucun timer permanent : NEST ne
travaille qu'en réponse à un message Windows. Seule exception : le thread STA
d'extraction des icônes, qui dort tant qu'aucune icône n'est demandée.

## D1 — Intégration au bureau : ancrage Z-order, sans reparentage

**Problème.** Les containers doivent être visibles sur le bureau, derrière toutes les
applications, absents de la barre des tâches et d'Alt+Tab, sans dépendre d'Explorer.

**Options évaluées.**

| Option | Verdict |
|---|---|
| Fenêtre enfant de `Progman`/`WorkerW` (message 0x052C, méthode des fonds animés) | Rejetée : non documentée, casse à chaque refonte d'Explorer, inexistante sous un shell alternatif. |
| Fenêtre *possédée* (owner) par `Progman` | Rejetée : une relation owner inter-processus attache les files d'entrée des deux threads ; un Explorer figé figerait NEST (et inversement). |
| `HWND_BOTTOM` seul | Insuffisant sous Explorer : la fenêtre bureau est elle-même tout en bas, le container passerait *dessous* et deviendrait invisible. Conservé comme **mode compatibilité**. |
| **Fenêtres top-level ancrées juste au-dessus de la fenêtre bureau** | **Retenue.** |

**Mise en œuvre.**

- Fenêtres `WS_POPUP` + `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` : pas de bouton de barre
  des tâches, pas d'entrée Alt+Tab, jamais activées (et `WM_MOUSEACTIVATE` →
  `MA_NOACTIVATE`). Elles ne volent donc jamais le focus.
- La fenêtre hébergeant `SHELLDLL_DefView` (sinon `Progman`) sert uniquement
  d'**ancre** : NEST place ses containers directement au-dessus via `SetWindowPos`,
  en ne déplaçant que ceux qui ne sont pas déjà en place. Les noms de classe sont
  utilisés comme indice, jamais comme interface garantie.
- Sans ancre (shell sans fenêtre bureau, Explorer en redémarrage) → **mode
  compatibilité** : `HWND_BOTTOM`. NEST ne dépend donc pas d'Explorer.
- `WM_WINDOWPOSCHANGING` refuse tout changement de Z-order non initié par NEST
  (drapeau `is_restacking`).
- Ordre entre containers : liste `z_order` dans `ContainerManager` ; un clic amène le
  container devant les autres containers, réappliquée au-dessus de l'ancre, donc
  jamais devant une application.
- **Win+D / Afficher le bureau** : un `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)`
  (API documentée, hors processus) détecte qu'une fenêtre de classe bureau passe au
  premier plan ; NEST se réancre au-dessus d'elle, puis à nouveau quand une
  application reprend le premier plan. Une seconde passe unique est programmée
  250 ms plus tard (Explorer termine parfois son réordonnancement après
  l'événement). Pas de sondage.
- `TaskbarCreated` (redémarrage du shell) : réenregistrement de l'icône de
  notification et redétection de l'ancre.

## D2 — État partagé et réentrance Win32

Les procédures de fenêtre accèdent à l'état via un `thread_local!` `RefCell`, avec
`try_borrow_mut`. Les messages réentrants envoyés de façon synchrone par nos propres
appels (`WM_WINDOWPOSCHANGED` pendant `SetWindowPos`, etc.) sont alors ignorés au
lieu de paniquer ; le modèle a déjà été mis à jour par l'appelant. Les boucles
modales (menus, boîtes de message) sont toujours exécutées état relâché. Les valeurs
nécessaires aux callbacks réentrants (`HWND` principal, message `TaskbarCreated`) sont
copiées dans des `Cell` indépendantes.

## D3 — Déplacement et redimensionnement natifs

`WM_NCHITTEST` renvoie `HTCAPTION` / `HTLEFT`… : Windows gère lui-même la boucle de
déplacement/redimensionnement (fluide, multi-écrans, au pixel près, sans grille).
Verrouillé → tout est `HTCLIENT` (sauf le bouton de minimisation). Minimisé → pas de
bord de redimensionnement.

## D4 — Minimisation au titre

Indépendante de la minimisation Windows. `Container::minimize` mémorise la hauteur
déployée et réduit la fenêtre à la barre de titre ; position, largeur et place dans
le Z-order sont conservées. Trois propriétés indépendantes : `minimized`, `locked`,
position dans `z_order`.

## D5 — DPI

Processus *per-monitor v2* : tout est en pixels physiques. Les métriques (barre de
titre, bords) dérivent de `GetDpiForWindow` ; `WM_DPICHANGED` applique le rectangle
suggéré et recalcule la hauteur minimisée. La persistance DPI-indépendante arrive en
V0.4.

## D6 — Rendu V0.1 en GDI (transitoire)

V0.1 dessine en GDI double-buffer : suffisant pour valider l'intégration, sans risque
supplémentaire. Limites connues : emojis monochromes, pas d'opacité par pixel, pas de
coins arrondis. **Remplacé en V0.2 par Direct2D + DirectWrite (voir D10)**
(`D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT` pour les emojis couleur, séquences ZWJ) et
une surface à transparence par pixel.

## D7 — Dépendances

- `windows` **0.58** (figée volontairement : API stable et maîtrisée ; la 0.101 existe,
  une montée de version sera une décision isolée et testée).
- `tracing` + `tracing-subscriber` (fmt) : journal dans `%LOCALAPPDATA%\NEST\logs\nest.log`,
  plafonné à 1 Mio avec une génération précédente.
- `windows-core` 0.58 (requis par la macro `#[implement]` des objets COM : `IDropTarget`).
- `serde` + `serde_json` (V0.2) : fichier de configuration `containers.json`.
- Aucune autre dépendance. Aucune activité réseau.

## D9 — GRID : logique pure, UI mince

GRID (disposition interne, [GRID.md](GRID.md)) est intégrée au modèle existant
(`Container::grid`, `Container::slots`), sans branche architecturale parallèle.
Dimensions encapsulées dans `GridSize`, valide par construction (1..=8). Le calcul de
disposition, la gestion de l'excédent et le sélecteur sont des types purs testés ; la
popup Direct2D ne fera que relayer les événements et dessiner l'état. GRID ne touche
ni `desktop/`, ni le Z-order, ni la minimisation. Les exceptions `dead_code` temporaires
ont été retirées en V0.2 ; les fonctions utilisées seulement par les tests portent
`#[cfg(test)]`.

## D8 — Instance unique

Mutex nommé `Local\NEST.SingleInstance` : une deuxième instance quitte immédiatement.

## D10 — Rendu V0.2 : fenêtres en couches + Direct2D logiciel

Chaque container est une fenêtre `WS_EX_LAYERED` présentée par `UpdateLayeredWindow`
à partir d'une DIB 32 bits prémultipliée, dans laquelle dessine un
`ID2D1DCRenderTarget` en mode **logiciel**. Raisons : transparence par pixel (opacité
du fond indépendante du texte et des icônes, coins arrondis, ombre) sans DirectComposition
ni dépendance au GPU ; emojis couleur par DirectWrite
(`D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT`). Le rendu est événementiel et coalescé
(`WM_NEST_RENDER`) : ~4–12 ms par image, rien au repos. La première création d'une
cible Direct2D charge WARP (~0,2–0,3 s, une seule fois) : elle est différée à la
boucle de messages pour ne pas retarder le démarrage (une fenêtre en couches reste
invisible jusqu'à sa première image). Coût : working set ~38 Mo (DLL partagées
d2d1, WARP, Shell) contre 12 Mo en V0.1 ; octets privés ~16 Mo.

## D11 — Glisser-déposer : OLE, LINK uniquement

Un `IDropTarget` par container (`RegisterDragDrop`). Lecture par
`SHCreateShellItemArrayFromDataObject` (Shell IDList Array : couvre fichiers, dossiers
et éléments virtuels comme « Ce PC »), CF_HDROP en secours. L'analyse statique de
rs-desktop (glisser par `SHDoDragDrop` + PIDL) confirme ce choix. L'effet renvoyé est
`DROPEFFECT_LINK` (sinon COPY), **jamais MOVE** : la source ne déplace ni ne supprime
jamais l'original. Détail : [DRAGDROP.md](DRAGDROP.md).

## D12 — Persistance avant le mode Organisation

`containers.json` versionné (`version`), écriture atomique (`.tmp` + `sync_all` +
renommage), `.bak` de la version précédente, sauvegardes de session ; un fichier
illisible est mis de côté, jamais écrasé. Le mode Organisation (seule opération qui
déplace un fichier) n'existe qu'au-dessus de cette persistance : chaque déplacement est
journalisé, annulé si la configuration ne peut être enregistrée, et réconcilié au
démarrage. Il ne concerne que les raccourcis `.lnk` / `.url` du bureau, avec
confirmation explicite, et n'écrase jamais un fichier. Détail :
[PERSISTENCE.md](PERSISTENCE.md).

## D13 — Canal d'automatisation de test

Actif uniquement avec `NEST_AUTOMATION=1` (et alors avec un dossier de données et un
mutex propres) : `WM_COPYDATA` vers la fenêtre principale, réponse dans un fichier du
dossier de données. Les commandes appellent les gestionnaires internes (survol, clic
du sélecteur, contrôles du panneau, dépôt OLE réel) et capturent le rendu. Aucun
`SendInput` : la souris et le clavier de l'utilisateur ne sont jamais simulés, et
l'instance de l'utilisateur n'est jamais touchée. En usage normal, le canal est fermé.

## D14 — Taille de l'exécutable

`opt-level = "s"` (avec LTO et strip) : 599 Ko au lieu de 776 Ko en `opt-level = 3`,
le temps de rendu étant dominé par Direct2D et non par le code de NEST.

## D15 — Éléments : références physiques, suivi des originaux sans surveillance

**Problème constaté.** Un dossier `__JEUX` affiché dans un container n'était plus
accessible depuis « Enregistrer sous » de Word. Diagnostic : NEST n'avait ni copié ni
déplacé le dossier ; il avait été déplacé, avec tout le contenu du bureau, vers
`Documents\Sauvegarde-Du-Bureau` par un glisser dans un gestionnaire de fichiers. NEST
gardait l'ancien chemin et continuait d'afficher l'élément sans signaler qu'il
n'existait plus.

**Principe.** Un container est un objet visuel. Un élément est une **référence** vers
un vrai fichier ou dossier Windows (`target`, chemin physique) ; nom personnalisé et
case sont des métadonnées de NEST. Les originaux ne dépendent jamais de NEST : arrêté,
NEST ne cache ni ne bloque rien, et les applications utilisent les chemins Windows
habituels.

**Options évaluées pour suivre les changements faits hors de NEST.**

- `ReadDirectoryChangesW` / `SHChangeNotifyRegister` sur les dossiers parents :
  rejeté. Un handle ouvert sur un dossier peut empêcher l'utilisateur de renommer
  ou de déplacer ce dossier ou ses parents pendant que NEST tourne, et
  `SHChangeNotify` dépend des applications qui émettent les notifications.
- Scrutation périodique : rejetée (pas de travail au repos).
- **Retenu : identité du fichier.** À l'ajout, NEST lit l'identifiant de fichier
  (`FileIdInfo`, 128 bits) et le numéro de série du volume. Quand le chemin n'existe
  plus, `OpenFileById` puis `GetFinalPathNameByHandleW` donnent le chemin actuel du
  même objet, comme le suivi de liens de Windows. Aucun handle n'est conservé.
  L'objet retrouvé dans la Corbeille est traité comme supprimé.

**Quand vérifier.** Au démarrage, à chaque changement de fenêtre au premier plan
(minuterie unique de 200 ms), à l'ouverture d'un élément et de son menu. Une requête
d'attributs par élément, aucun travail au repos.

**Limites.** Un déplacement vers un autre volume, une copie suivie d'une suppression,
ou un élément enregistré par une ancienne version sans identité ne peuvent pas être
suivis automatiquement. L'élément est alors marqué introuvable (icône estompée, pastille
« ! »), et « Indiquer le nouvel emplacement… » le rattache. Les autres éléments
introuvables du même ancien dossier qui existent dans le nouveau sont proposés en une
fois.

**Opérations disque explicites.** Chacune est un choix distinct du menu, jamais une
conséquence d'une autre action :

- « Nouveau dossier… » crée un vrai dossier, sans jamais remplacer l'existant ;
- « Renommer sur le disque… » utilise `MoveFileExW` sans remplacement ;
- « Supprimer du disque… » envoie à la Corbeille après confirmation, avec un
  avertissement de Windows si le volume n'a pas de Corbeille ;
- « Retirer du container » ne touche jamais au disque.

Aucune dépendance à Explorer.exe : seules des API de `kernel32` et `shell32` sont
utilisées, ainsi que la boîte de dialogue de fichiers standard.

## D16 — Container = organisation visuelle, jamais un emplacement de stockage

**Constat.** « Les éléments d'un container ne sont plus visibles dans `Desktop` depuis
le gestionnaire de fichiers. » Audit (18/12/2026) :

- le dossier `Desktop` ne contient plus que `__PROJETS`, **qui est lui-même dans un
  container** (Coding) et reste visible : l'appartenance à un container ne cache rien ;
- les 29 autres éléments ont été déplacés physiquement vers
  `Documents\Sauvegarde-Du-Bureau` le 18/12 vers 08:53 (dossier créé à 08:52:57, glisser
  de 30 éléments depuis un gestionnaire de fichiers dans le journal de NEST). Ni NEST
  (aucun code de déplacement de dossier, pas de journal Organisation, pas de dossier
  `shortcuts\`) ni les binaires WinRust ne contiennent ce nom de dossier ;
- aucun attribut Hidden / System sur ces éléments (seuls les `desktop.ini`) ;
- le bureau est dessiné par **WinRust** (`rs-shell` + `rust-explorer --desktop`,
  projet tiers open source, github.com/Lemxy/WinRust), qui affiche le contenu réel de
  `Desktop` ; il n'a qu'un réglage global « Masquer les icônes du bureau », pas de
  filtre par élément, et ne connaît pas NEST.

**Principe.** Un container est un regroupement logique et visuel. Y ajouter, en
retirer ou déplacer un élément entre containers ne modifie que `containers.json` :
jamais l'emplacement, les attributs, les permissions ni l'existence du fichier.

**Conséquences dans NEST.**

- « Ranger dans NEST (retirer du bureau)… » n'est plus proposé : il déplaçait le
  raccourci vers `%LOCALAPPDATA%\NEST\shortcuts\`, ce qui lie l'appartenance à un
  emplacement physique. Les raccourcis rangés par une version précédente restent
  restaurables (menu, zone de notification, réparation au démarrage).
- Masquer une icône libre du bureau est l'affaire **du programme qui dessine le
  bureau**, pas du système de fichiers. NEST publie pour lui
  `%LOCALAPPDATA%\NEST\desktop-filter.txt` : les chemins des éléments situés
  directement dans le bureau de l'utilisateur ou le bureau public et affichés dans un
  container (format décrit dans `src/shell/desktop_filter.rs` ; `# pid=` permet
  d'ignorer une liste laissée par un NEST arrêté brutalement ; liste vidée quand NEST
  quitte). Le fichier n'est réécrit que s'il change (écriture atomique).
- Ce filtre ne doit s'appliquer qu'au rendu des icônes du bureau, jamais à une
  liste de dossier, une boîte Ouvrir / Enregistrer ou une énumération de `Desktop`.

**Options rejetées.** Attributs Hidden / System (interdits, et visibles partout
ailleurs) ; déplacer les fichiers (contraire au principe) ; écrire dans la
configuration de WinRust (`desktop-icons.txt`, format privé d'un autre programme) ;
redessiner tout le bureau dans NEST (doublon d'un composant existant, hors périmètre).

**Limite (levée par D17).** Tant que le bureau WinRust ne lit pas `desktop-filter.txt`, un
élément du bureau rangé dans un container apparaît aussi comme icône libre. La
modification relève de WinRust (lecture du fichier, filtrage au seul rendu du
bureau, rechargement quand le fichier change).

## D17 — Moteur de bureau autonome (calque NEST facultatif)

**Décision.** NEST masque lui-même les icônes rangées, sans dépendre du shell : quand
l'utilisateur l'active, NEST dessine le bureau — fond d'écran de Windows et icônes
*libres* — dans une fenêtre par écran, posée juste au-dessus de la fenêtre de bureau
du shell et sous les containers. Étude, matrice comparative et architecture :
[DESKTOP-ENGINE.md](DESKTOP-ENGINE.md).

**Pourquoi pas une action sur le bureau du shell.** Filtrer, vider ou recouvrir la vue
d'icônes d'Explorer est propre à Explorer, non supporté ou dangereux après un crash
(icônes perdues, icônes cachées encore sélectionnables). La vue de dossier de Windows
hébergée par NEST (`IExplorerBrowser` + `IFolderFilter`) filtre bien mais ne peut pas
afficher le fond d'écran (essai `examples/eb_probe.rs`).

**Garanties.**

- Le shell n'est jamais modifié : ni attribut, ni réglage, ni registre, ni
  injection, ni fichier déplacé. Son bureau est seulement couvert.
- Le calque n'existe que dans le processus NEST : arrêt, crash, désinstallation ou
  échec de démarrage laissent le bureau du shell complet à l'écran. Rien à
  restaurer ; la préférence seule est enregistrée.
- Désactivé par défaut ; zone de notification › « Bureau NEST : masquer les icônes
  rangées » ; menu du bureau › « Désactiver le bureau NEST ».
- Fichiers lus seulement : contenu des dossiers Bureau (utilisateur et public),
  réglages d'Explorer (fichiers cachés, extensions, icônes système), fond d'écran.
- Aucun travail au repos : notifications de changement sur les dossiers Bureau
  (un fil en attente), `WM_SETTINGCHANGE` pour le fond, `WM_DISPLAYCHANGE` pour les
  écrans.
- `desktop-filter.txt` (D16) reste publié pour un dessinateur de bureau tiers ; il
  n'est requis par rien.

- Icônes libres (stabilisation) : positions par écran (nom de périphérique + DIP)
  dans `desktop-layout.json`, alignement facultatif sur la grille, placement
  automatique, repli sur les écrans présents quand un écran manque sans perdre la
  position enregistrée (`desktop::placement`, logique pure testée). Sélection
  multiple, lasso, clavier, F2 (renommage sur le disque sans écraser), menus
  adaptés. Glisser sur le calque = repositionner (cible du calque : effet NONE) ;
  aucune suppression de fichier depuis le calque (Suppr sans effet).
- Contrairement aux containers, le calque prend le **focus clavier** quand on clique
  dessus (`SetForegroundWindow`), pour la navigation au clavier ; son ordre Z ne
  change pas (`WM_WINDOWPOSCHANGING` refuse toujours) et `WS_EX_TOOLWINDOW` le garde
  hors d'Alt+Tab. Alt+F4 y est ignoré.
- Fond d'écran : en plus de `SPI_SETDESKWALLPAPER`, une empreinte sans appel COM
  (registre + dates des copies transcodées) est comparée à chaque changement de
  premier plan (diaporama).

**Limites.** Voir [DESKTOP-ENGINE.md](DESKTOP-ENGINE.md) (fonds animés recouverts, pas
de mode transparent, non testé sous Explorer.exe ni sur deux écrans réels sur ce
poste ; procédure : [TEST-DESKTOP-ENGINE.md](TEST-DESKTOP-ENGINE.md)).

## D18 — Calque du bureau limité à la zone de travail (anomalie A1)

**Constat (campagne PC-CLI01, Windows 11 standard, 22/12/2026).** La barre des tâches
disparaît quand le calque du bureau NEST passe au premier plan (T02, T14, T17, T18,
reproduction volontaire). Elle porte alors `topmost=False` et revient dès qu'une autre
fenêtre est activée.

**Cause.** Le calque était une fenêtre `WS_POPUP` de la taille exacte de l'écran
(`rcMonitor`). Windows 11 prend une fenêtre au premier plan qui couvre tout un écran pour
une application plein écran : la barre des tâches de cet écran perd son état
« toujours visible », et « Ne pas déranger » automatique peut s'activer.

**Décision.**

- Chaque calque couvre la **zone de travail** de son écran (`rcWork`) : il ne recouvre
  plus jamais une barre des tâches, quelle que soit sa position (bas, haut, gauche,
  droite). Fonction pure `monitors::layer_rect`, testée.
- Si la zone de travail est l'écran entier (barre masquée automatiquement, ou écran sans
  barre), **1 pixel** reste libre sur le bord de la barre masquée
  (`ABM_GETAUTOHIDEBAREX`), en bas s'il n'y en a pas : le calque n'est jamais une
  fenêtre plein écran. Ce pixel montre le bureau du shell, dessous (même fond).
- Le fond d'écran est composé pour l'écran entier, comme Windows, puis découpé à la
  fenêtre du calque (`wallpaper::crop`) : il reste aligné avec ce que Windows montre
  sous la barre. `Span` utilise l'union des écrans, pas celle des calques.
- La grille des icônes reste la zone de travail (inchangée sauf pour le pixel libre).
- Tout `WM_SETTINGCHANGE` ou `WM_DISPLAYCHANGE` programme une vérification (500 ms) :
  le calque compare écrans, zones de travail, masquage et DPI, et ne se reconstruit
  que si l'un d'eux a changé (barre déplacée, masquage activé, écran ajouté).

**Rejeté.** `ITaskbarList2::MarkFullscreenWindow(FALSE)` (n'empêche pas la détection
automatique) ; ne jamais prendre le premier plan (perte de la navigation au clavier) ;
un nom de classe de bureau du shell (usurpation, et confusion avec l'ancre D1).

## D19 — Glisser-déposer depuis le calque : trace et refus des pointeurs déplacés (A2)

**Constat (PC-CLI01, T20, 1re tentative).** Glisser `__JEUX` de (43,128) vers le container
GAMING (299,292) : le journal montre 9 « drag enter on container 1 » en 750 ms sans
dépôt, puis « moved by (1663, 688) » : le dépôt a eu lieu **sur le calque** en
(1706, 816), à 1 500 px de la cible, et l'icône a été envoyée en bas à droite. Le
déplacement fantôme de NEST-test-1 (150, 250) pendant un diagnostic a la même forme :
un clic devenu glisser parce que le curseur a sauté.

**Cause probable (à confirmer par une reproduction contrôlée).** Le pointeur n'était pas déplacé seulement par la souris : OLE
voyait le curseur alterner entre la cible et un point fixe éloigné (une nouvelle
entrée sur le container à chaque aller-retour, toutes les ~80 ms). C'est la signature
d'un second programme qui positionne le curseur pendant le glisser ; dans la VM,
probablement l'intégration du pointeur de VMware, qui replace le curseur invité à la
position du pointeur de l'hôte. Les conversions de coordonnées ne sont pas en cause : processus
per-monitor v2, `POINTL` d'OLE et `GetCursorPos` en pixels physiques d'écran, et le
déplacement appliqué est exactement point de dépôt − point d'appui.

**Décision.**

- Tout point qu'une cible NEST (calque ou container) reçoit pendant un glisser parti du
  calque est enregistré avec l'heure et la cible (`desktop::dragcheck`, logique pure
  testée). Une ligne `desktop drag summary` résume chaque glisser : point d'appui,
  nombre de points, parcours compressé (`L×9 C1×21`), dernier point, durée, effet,
  résultat ; `layer-ctl last-drag` la renvoie aux tests.
- Avant d'exécuter un dépôt, la trace est contrôlée : premier point déjà à plus d'un
  tiers de la diagonale (300 px au moins) du point d'appui, ou deux sauts de cette
  taille en sens opposés à moins d'une seconde → **le dépôt est annulé** : effet NONE,
  rien n'est déplacé ni ajouté, l'icône garde sa place. Valable sur le calque comme
  sur un container.
- Un geste rapide de l'utilisateur (un seul long saut, sans retour) reste accepté.
- Un dépôt refusé par un container (effet NONE) ne déplace jamais l'icône : OLE
  n'appelle alors que `DragLeave` ; le calque ne bouge une icône que lors d'un dépôt
  effectif sur lui-même.

## D20 — Focus clavier rendu après un menu ou une boîte de dialogue (A4)

**Constat (PC-CLI01, T31, reproduit 2 fois).** Après un menu ouvert par Maj+F10 et fermé
par Échap, le premier plan reste sur `NEST.Main` (fenêtre cachée) : la touche Menu ne
fait plus rien, les touches suivantes ne vont nulle part.

**Cause.** `TrackPopupMenu` exige que la fenêtre propriétaire du menu soit au premier
plan ; NEST y place sa fenêtre principale cachée (`SetForegroundWindow(main)`) et ne
rendait jamais le premier plan.

**Décision** (`ui::focus::Saved`, utilisé par chaque menu et par les boîtes de dialogue
dont le propriétaire est caché) :

- avant le menu ou la boîte : mémoriser la fenêtre au premier plan et le focus clavier ;
- après : si la fenêtre cachée (ou la boîte) a toujours le premier plan, le rendre à
  une fenêtre NEST du même fil (calque du bureau, paramètres) avec son focus, et à la
  fenêtre d'un autre programme seulement si aucune commande n'a été choisie (une
  commande peut ouvrir une fenêtre qui doit passer devant) ;
- rien si une autre fenêtre a pris le premier plan entre-temps (clic ailleurs).

La sélection des icônes n'est pas touchée. Les menus clavier (Maj+F10, touche Menu,
`WM_CONTEXTMENU` avec lParam −1) s'ouvrent à l'icône qui a le focus, comme dans
l'Explorateur, et non plus au curseur.

## D21 — Champ de renommage affiché depuis le début (A3)

**Constat (PC-CLI01, T32).** À l'ouverture de « Renommer », le champ n'affichait que
« xt », la fin de `NEST-test-3.txt`.

**Cause.** Le champ (EDIT natif, `ES_AUTOHSCROLL`) est créé petit avec la boîte, son texte
sélectionné (curseur à la fin, donc défilé vers la fin), puis agrandi à sa taille
finale : un EDIT d'une ligne garde le défilement horizontal qu'il avait étant petit.

**Décision.** Après chaque dimensionnement du champ (ouverture, changement de DPI), le
curseur est ramené au début puis la sélection est rétablie : le nom s'affiche depuis son
premier caractère ; un nom plus large que le champ montre la fin de la sélection, comme
dans Windows. `dialog-state` renvoie `first_visible` (premier caractère visible,
`EM_GETFIRSTVISIBLELINE`) et la sélection pour les tests. Le refus d'écraser un nom
existant (`rename_on_disk`, `MoveFileExW` sans remplacement) est inchangé.

## D22 — Ergonomie du bureau NEST : nouveau dossier, icônes hors des containers

**Nouveau dossier.** Le menu du fond du bureau NEST propose « Nouveau dossier »
(Ctrl+Maj+N au clavier). NEST crée un **vrai dossier** dans le dossier Bureau de
l'utilisateur, nommé comme Windows (« Nouveau dossier », puis « Nouveau dossier (2) »…),
sans jamais remplacer un fichier ou un dossier existant (`fsref::create_unique_folder`,
testé). L'icône apparaît au point du menu (au curseur pour le raccourci s'il est sur le
calque, sinon à la première cellule libre), sélectionnée ; la boîte « Nouveau dossier »
propose aussitôt de le renommer (Annuler garde le nom par défaut ; un nom déjà utilisé
est refusé).

**Icônes hors des containers.** Les fenêtres des containers visibles sont des
obstacles pour le placement (`placement::place` / `settle`, logique pure testée) :

- une icône placée automatiquement (sans position enregistrée) ne chevauche jamais un
  container ; s'il ne reste aucune cellule libre hors des containers, la première
  cellule libre est prise (toujours à l'écran) ;
- une icône posée à la main reste là où elle a été lâchée (positionnement libre
  conservé), sauf si elle serait **entièrement** cachée par un container : elle va
  alors à la cellule libre la plus proche hors des containers ; avec l'alignement sur
  la grille, une cellule chevauchant un container est évitée quand une autre est libre ;
- une icône dont la position enregistrée est entièrement recouverte (container déplacé
  ou agrandi par-dessus) est affichée ailleurs, **sans perdre sa position** : elle y
  revient quand le container s'en va. « Entièrement » = aucun des cinq points testés
  (centre et coins intérieurs de la cellule) n'est visible ;
- les zones des containers sont relues à chaque disposition et après chaque
  changement de container (déplacement, taille, minimisation, création, suppression :
  minuterie d'enregistrement existante, aucun sondage).

## D23 — Containers accessibles (UI Automation, clavier)

**Constat (PC-CLI01, T33).** Les containers n'exposaient aucun élément à UI Automation :
le Narrateur annonçait « NEST container » sans contenu.

**Décision.**

- Le module `ui::uia` gagne un type d'élément **Item** (liste) : modèles Invoke (ouvrir)
  et SelectionItem (sélectionner, ajouter à / retirer de la sélection, conteneur de
  sélection), propriétés `ItemType` (Dossier, Fichier, Application, Raccourci,
  Raccourci Internet, Élément système), `PositionInSet` / `SizeOfSet` (« 3 sur 12 »),
  `IsOffscreen` ; une source peut nommer sa fenêtre et lui donner un rôle (`root`).
- Chaque container est une **liste** nommée « Container <titre> » ; chaque élément a
  son nom, son type, son chemin en texte d'aide (« Introuvable : … » s'il manque), ses
  limites, sa sélection, son focus clavier. Un container minimisé n'expose rien.
  Les icônes du bureau NEST utilisent le même type (liste « Bureau NEST »).
- **Clavier.** Un clic ne fait toujours pas passer un container devant les applications
  (D1, `MA_NOACTIVATE`, Z-order refusé), mais un clic dans sa zone d'éléments lui donne
  le clavier, l'élément cliqué devenant l'élément focalisé (correction trouvée par T44
  en validation LOT 7 : sans elle, flèches et touche Menu restaient sans effet après un
  clic). Il reçoit aussi le clavier quand un lecteur d'écran y place le focus (UIA
  `SetFocus`), ou par **F6** depuis le bureau NEST (F6 / Maj+F6 : container suivant / précédent, puis retour au
  bureau). Flèches (focus, sélection), Maj+flèche (étendre), Ctrl+flèche (focus seul),
  Origine / Fin, Espace, Ctrl+Espace, Ctrl+A, Entrée (ouvrir), Maj+F10 / touche Menu
  (menu de l'élément, ouvert à l'élément), Échap (retour au bureau NEST). L'élément
  focalisé (jamais une case vide) est entouré d'un cadre et défile dans la vue. La place dans le Z-order ne
  change pas (`WM_WINDOWPOSCHANGING`) ; Alt+F4 est ignoré par un container.
- Navigation pure testée (`app::access::next_slot` : cases vides sautées) ;
  automatisation : `container-uia <id>`, `container-key <id> <vk> [ctrl] [shift]`.