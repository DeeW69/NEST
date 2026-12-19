# Moteur de bureau autonome — étude, matrice, architecture

Date : 19/12/2026. Décision : [ARCHITECTURE.md](ARCHITECTURE.md), D17. Validation :
[VALIDATION-DESKTOP-ENGINE.md](VALIDATION-DESKTOP-ENGINE.md).

## Besoin

Un élément du bureau rangé dans un container doit disparaître des icônes libres du
bureau, sans changer son chemin, ses attributs ni sa visibilité dans les autres
applications. NEST doit le faire seul, sur un Windows standard comme sous un shell
tiers (WinRust ici), sans modifier ce shell, sans injection, sans pilote, sans
service, sans attribut Hidden / System. Si le masquage est impossible, les icônes
doivent rester affichées plutôt que disparaître.

## Solutions étudiées

### A. Intégration native au bureau du shell (Win32 / COM sur la vue d'Explorer)

Agir sur la vue d'icônes que dessine le shell (`SHELLDLL_DefView` / `SysListView32`
d'Explorer) :

- **A1 — filtre `IFolderFilterSite` sur la vue du bureau, depuis NEST.** La vue
  s'obtient en dehors d'Explorer (`IShellWindows::FindWindowSW(SWC_DESKTOP)`),
  mais le filtre serait un objet COM de NEST appelé *par Explorer* pour chaque
  élément, à travers les processus. Aucune garantie de marshaling de
  `IFolderFilter`, et comportement inconnu si NEST disparaît pendant une
  énumération. Explorer uniquement.
- **A2 — retirer ou déplacer les éléments du `SysListView32`** (`LVM_DELETEITEM`,
  positions hors écran par `IFolderView::SelectAndPositionItems`). Le modèle de la
  vue se désynchronise ; l'organisation automatique ou F5 ramène les icônes ; des
  icônes repoussées hors écran le restent après un arrêt brutal (contraire à
  « privilégier l'affichage »). Explorer uniquement, comportement non documenté.
- **A3 — recouvrir les icônes rangées par des pastilles de fond d'écran**, à leurs
  positions (`IFolderView::GetItemPosition`). Les icônes masquées restent
  sélectionnables au clavier et au lasso : un lasso + Suppr enverrait à la Corbeille
  des éléments invisibles. Suivi des positions coûteux. Explorer uniquement.

### B. Moteur de rendu propre à NEST

NEST dessine lui-même le bureau — fond d'écran Windows et icônes **libres** — dans
une fenêtre par écran, posée juste au-dessus de la fenêtre de bureau du shell et
sous les containers. Le shell n'est pas modifié : son bureau est seulement couvert.

- **B′ — héberger la vue de dossier de Windows (`IExplorerBrowser`) avec un filtre
  `IFolderFilter`.** Testé (`examples/eb_probe.rs`, dossier de test) : le filtre
  documenté fonctionne (éléments filtrés absents, fichiers intacts), mais la vue
  est un panneau d'Explorateur opaque : `IVisualProperties::SetWatermark` renvoie
  `E_NOTIMPL` (pas de fond d'écran possible), la couleur de texte demandée n'est pas
  appliquée (texte noir sur fond blanc). Inutilisable comme bureau.
- **B — rendu Direct2D de NEST (retenu).** Réutilise le rendu, les icônes,
  l'accessibilité et l'ancrage déjà validés pour les containers.

### C. Architecture hybride avec détection des capacités

Choisir A sous Explorer, B ailleurs. Hérite des défauts de A sous Explorer (non
documenté, risqué après crash) et double le code à maintenir. Retenu seulement
sous une forme minimale : B partout, et détection de ce qui varie réellement (fenêtre
de bureau du shell à laquelle s'ancrer, fond d'écran disponible), avec
`desktop-filter.txt` comme interface **facultative** pour un dessinateur de bureau
tiers qui voudrait filtrer lui-même.

## Matrice comparative

| Critère | A1 filtre distant | A2 liste d'Explorer | A3 pastilles | B′ vue hébergée | **B moteur NEST** | C hybride A+B |
|---|---|---|---|---|---|---|
| Windows 10 / 11 | Oui (API Vista+) | Oui | Oui | Oui (vérifié 11) | **Oui** (D2D, WIC, `IDesktopWallpaper` : Windows 8+) | Oui |
| Explorer.exe | Oui | Oui | Oui | Indépendant | **Indépendant** (le recouvre) | Oui |
| Shells tiers (WinRust…) | **Non** | **Non** | **Non** | Indépendant | **Oui** (vérifié sous WinRust) | Partiel |
| Stabilité | Inconnue (rappels inter-processus) | Faible (vue désynchronisée) | Faible (positions à suivre) | Bonne | **Bonne** (aucune action sur le shell) | Celle de A |
| CPU au repos | ~0 | ~0 | Suivi des positions | ~0 | **0 ms mesuré** | — |
| RAM | ~0 | ~0 | Faible | Vue Explorer complète | **+30 Mo env.** (fond + image, 1920×1200) | Somme |
| Glisser-déposer | Natif | Natif | Natif, mais vers des icônes cachées | Natif | **Source et cible shell** (données shell, dépôt confié au dossier Bureau) | Mixte |
| Accessibilité | Native | Native | **Trompeuse** (icônes cachées encore lues) | Native | **UIA** (éléments de liste, Invoke) | Mixte |
| Après un crash de NEST | Inconnu | Icônes perdues jusqu'à F5 | Pastilles disparues, icônes revues | Fenêtre disparue | **Bureau du shell intact, tout visible** | Celui de A |
| API | Documentées, usage inter-processus non garanti | Messages documentés, usage non supporté | Documentées | Documentées | **Documentées** | Mixte |
| Risque mise à jour Windows | Moyen | **Élevé** | Moyen | Faible | **Faible** | Élevé |
| Maintenance | Moyenne | Élevée | Élevée | Faible, mais rendu impossible | **Moyenne** (fonctions du bureau à réécrire) | **Élevée** |
| Conformité aux contraintes | Explorer seulement | Non (non supporté, mauvais après crash) | Non (sécurité) | Non (pas de fond d'écran) | **Oui** | Non |

**Choix : B**, avec la détection minimale de C. C'est la seule solution qui
fonctionne sous tout shell, ne touche pas au shell, et dont l'échec (crash,
arrêt, désinstallation, impossibilité de démarrer) laisse le bureau du shell
complet à l'écran.

## Architecture

| Rôle demandé | Module | Responsabilité |
|---|---|---|
| ContainerManager | `container::manager` (existant) | Containers et appartenance, persistance |
| DesktopEngine | `desktop::engine` | Calque : une fenêtre par écran, cycle de vie, rendu, souris, menus, glisser-déposer, UIA, surveillance des dossiers Bureau |
| DesktopIconProvider | `desktop::provider` | Contenu réel des dossiers Bureau (utilisateur + public), icônes système choisies dans Windows, réglages d'affichage d'Explorer, exclusion des éléments rangés, tri |
| DesktopIconRenderer | `desktop::layout` + `desktop::placement` + `desktop::engine` (rendu) | Grille par écran (DPI), positions libres ou alignées, placement automatique, repli d'un écran absent ; dessin Direct2D des icônes, libellés, sélection, focus et lasso |
| (fond d'écran) | `desktop::wallpaper` | Image de Windows par écran (`IDesktopWallpaper`, puis réglages classiques, puis copie transcodée, puis couleur) décodée par WIC |
| FileSystemResolver | `shell::fsref` (existant) | Identité des originaux, suivi des déplacements, opérations disque explicites |
| ShellIntegration | `desktop::integration` (existant) | Ancrage au-dessus de la fenêtre de bureau du shell, quel qu'il soit ; `TaskbarCreated` |
| RecoveryManager | structurel + `app` | Rien à restaurer : le calque n'existe que dans le processus ; `stop()` à la fermeture, `desktop-filter.txt` vidé ; préférence relue au démarrage |
| (interface facultative) | `shell::desktop_filter` | `desktop-filter.txt` pour un dessinateur de bureau tiers ; jamais requis |

Flux : une modification d'appartenance (`App::schedule_save`) envoie la nouvelle
liste au moteur, qui recalcule les icônes libres et redessine. Un changement dans un
dossier Bureau (fil d'attente sur les notifications de changement) déclenche une
actualisation différée de 150 ms. Un changement de fond d'écran (`WM_SETTINGCHANGE`)
recompose le fond ; un changement d'écran ou de barre des tâches reconstruit les
fenêtres.

Le calque est **désactivé par défaut** : zone de notification › « Bureau NEST :
masquer les icônes rangées ». Préférence enregistrée dans `containers.json`
(`preferences.desktop_layer`).

## Stabilisation (lots 2 et 3) : icônes libres et multi-écran

**Positions.** Chaque icône peut être posée librement. Sa position est enregistrée
dans `desktop-layout.json` (dossier de données NEST, écriture atomique, jamais dans
les dossiers Bureau) sous la forme : nom de périphérique de l'écran
(`\\.\DISPLAY1`) + décalage en DIP depuis le coin de la zone de travail. Elle
survit donc aux changements de DPI et de résolution (une position hors de l'écran
est ramenée dans la zone de travail). Clé : chemin en minuscules (ou nom d'analyse
`::{CLSID}` d'une icône système) ; un renommage par NEST déplace la clé.

**Grille.** « Aligner les icônes sur la grille » (activé par défaut, menu du fond) :
la position est arrondie à la cellule la plus proche et deux icônes ne partagent
jamais une cellule (cellule libre la plus proche). Désactivé : la position est
gardée au pixel près. « Réorganiser les icônes » efface les positions : retour aux
colonnes.

**Placement automatique.** Une icône sans position (nouvelle, ou dont l'écran est
absent) prend la première cellule libre, colonne par colonne, écran principal
d'abord puis les autres. Une icône déposée sur le calque depuis un autre
emplacement, ou sortie d'un container en la relâchant sur le calque, est placée au
point de dépôt.

**Écran débranché.** Les icônes d'un écran absent sont placées comme des nouvelles
sur les écrans présents, **sans effacer leur position enregistrée** : elles
reviennent quand l'écran revient. Toute icône reçoit toujours une place dans une
zone de travail visible (au pire superposée à la dernière cellule de l'écran
principal quand tout est plein) : aucune ne devient inaccessible.
`WM_DISPLAYCHANGE` / `SPI_SETWORKAREA` reconstruisent les fenêtres (une par
écran, coordonnées négatives comprises, DPI de chaque écran) et recalculent les
places. La logique est pure (`desktop::placement`) et testée avec des écrans
synthétiques : coordonnées négatives, DPI mixtes, écran absent puis revenu,
changement d'écran principal, débordement.

**Sélection et clavier.** Clic (sélection simple), Ctrl+clic (ajoute / retire),
lasso depuis une zone vide (Ctrl : ajoute à la sélection), Ctrl+A, Échap. Un clic
donne le focus clavier au calque (`SetForegroundWindow`, ordre Z inchangé : le
calque continue de refuser tout changement d'ordre qui ne vient pas de NEST ;
`WS_EX_TOOLWINDOW` le garde hors d'Alt+Tab). Flèches : icône voisine dans la
direction (géométrique, comme Explorer) ; Maj+flèche étend, Ctrl+flèche déplace le
focus seul, Ctrl+Espace bascule ; Début / Fin ; Entrée ouvre la sélection
(confirmation au-delà de 15) ; F2 renomme ; F5 actualise ; Maj+F10 ou touche Menu
ouvre le menu. Alt+F4 sur le calque est ignoré. **Suppr ne fait rien** : NEST ne
supprime aucun fichier depuis le bureau.

**Renommer (F2).** Boîte de saisie NEST, puis renommage sur le disque du fichier ou
dossier, refusé si le nom existe déjà (rien n'est écrasé) ; les éléments de
container qui le référencent, la position et la sélection suivent. Une icône
système ne se renomme pas.

**Glisser-déposer.** Glisser une ou plusieurs icônes *sur le calque* : simple
repositionnement (la cible du calque répond « aucun effet » : aucun fichier n'est
touché). Vers un container : référence ajoutée (D11). Vers un dossier ou une
application : glisser du shell, la cible décide ; NEST ne supprime jamais après un
glisser. Depuis un container, relâcher un élément du bureau sur le calque : il
quitte le container (organisation visuelle seulement, D16) et apparaît au point de
relâchement. Déposer un fichier venu d'ailleurs : confié à la cible du dossier
Bureau (même résultat que sur le bureau Windows), l'icône apparaît au point de
dépôt.

**Menus.** Icône(s) : Ouvrir (ou « Ouvrir les N éléments »), Ranger dans un
container ›, Copier le chemin (tous les chemins), Ouvrir l'emplacement, Renommer,
Propriétés (une seule icône pour ces trois derniers). Fond : Créer un container,
Actualiser, Aligner les icônes sur la grille, Réorganiser les icônes, Paramètres
d'affichage, Personnaliser, Désactiver le bureau NEST.

**Rendu.** Seuls les écrans concernés sont redessinés (survol, sélection, focus,
lasso) ; les icônes sont extraites à la taille du DPI de leur écran.

## Étude graphique (lot 4)

| Sujet | État | Détail |
|---|---|---|
| Fond d'écran par écran | ✅ pris en charge | `IDesktopWallpaper::GetWallpaper` par écran, mode d'ajustement, couleur de fond ; « Étendre » (Span) composé sur l'écran virtuel |
| Diaporama Windows | ✅ pris en charge (non vérifié en réel) | Windows ne diffuse pas toujours `WM_SETTINGCHANGE` à chaque image : une **empreinte peu coûteuse** (valeurs du registre + dates des copies `Transcoded*` du thème, sans appel COM ni décodage) est comparée à chaque changement de premier plan et au réveil ; recomposition seulement si elle a changé |
| Changement de fond dynamique | ✅ | `SPI_SETDESKWALLPAPER` reçu par les fenêtres du calque, plus l'empreinte ci-dessus |
| Fonds animés (vidéo, Wallpaper Engine, Lively…) | ❌ non pris en charge | ces outils dessinent dans une fenêtre placée **sous** la fenêtre de bureau du shell (`WorkerW`) ; le calque opaque les recouvre. Les afficher demanderait soit de lire leur image en continu (capture d'écran permanente : coût CPU/GPU, fragile), soit un calque transparent (ci-dessous). Volontairement non implémenté |
| Rendu transparent sans les icônes natives | ⚠️ faisable seulement sous condition, non implémenté | un calque transparent laisserait voir les icônes du shell dessous. Il n'est utilisable que si le shell masque lui-même ses icônes : sous Explorer, « Afficher les icônes du bureau » désactivé (`HideIcons`), réglage de l'utilisateur que NEST ne doit pas modifier ; sous WinRust, aucun réglage équivalent connu. De plus, un pixel d'alpha 0 dans une fenêtre en couches laisse passer les clics : il faudrait un alpha minimal de 1, et le shell recevrait quand même ses propres raccourcis clavier. Non testable sur ce poste (WinRust), donc non implémenté : le calque reste opaque, ce qui est la seule façon de garantir qu'aucune icône rangée ne transparaît |

Conclusion : le mode opaque est conservé. Un mode « transparent » ne serait
envisageable que comme option explicite, sous Explorer, quand l'utilisateur a
lui-même masqué les icônes du bureau, et après validation sur un vrai Explorer.

## Limites

- Pas de sous-menu « Nouveau » ni du menu complet du shell ; pas de renommage
  « en place » (boîte de saisie NEST) ; pas de Maj+clic pour une plage.
- Glisser plusieurs icônes vers l'extérieur : si le shell refuse un objet de
  données commun (éléments du Bureau utilisateur et du Bureau public mélangés),
  seule la première est glissée.
- Copier sur le calque avec Ctrl (dupliquer un fichier comme sur le bureau
  Windows) : non ; un glisser sur le calque ne fait que repositionner.
- Positions associées au nom de périphérique Windows (`\\.\DISPLAYn`) : si Windows
  renumérote les écrans, les icônes concernées sont replacées automatiquement
  (positions conservées pour le nom d'origine).
- Fonds animés recouverts (voir l'étude graphique).
- Non testé sous Explorer.exe, sur deux écrans réels, ni au Narrateur sur ce poste :
  procédure manuelle dans [TEST-DESKTOP-ENGINE.md](TEST-DESKTOP-ENGINE.md).
