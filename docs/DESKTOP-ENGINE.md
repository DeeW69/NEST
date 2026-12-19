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
| DesktopIconRenderer | `desktop::layout` + `desktop::engine` (rendu) | Grille du bureau (colonnes, DPI), dessin Direct2D des icônes et libellés |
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

## Limites du prototype

- Disposition automatique en colonnes seulement : pas de placement libre ni de
  positions mémorisées ; au-delà de la capacité de l'écran, les icônes ne sont pas
  affichées.
- Pas de focus clavier, de sélection multiple ni de lasso, pas de renommage en
  place, pas de sous-menu « Nouveau » ; menu contextuel propre à NEST (Ouvrir,
  Ranger dans un container, Copier le chemin, Ouvrir l'emplacement, Propriétés),
  pas le menu complet du shell.
- Icônes sur l'écran principal seulement ; les autres écrans montrent le fond.
- Fond animé (Wallpaper Engine, vidéo) et éléments dessinés par le shell sur son
  bureau : recouverts tant que le calque est actif.
- Non testé sous Explorer.exe sur ce poste (le shell est WinRust ; lancer Explorer
  comme shell aurait perturbé la session). Le calque s'ancre comme les containers.
