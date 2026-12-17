# NEST — Architecture et décisions techniques

## Vue d'ensemble (V0.1.0)

```
src/
├── main.rs                 journalisation, instance unique, DPI per-monitor v2
├── app.rs                  état applicatif, fenêtre principale cachée, tray, menus, hook
├── container/
│   ├── model.rs            modèle pur d'un container (rect, minimisé, verrouillé, grille)
│   ├── grid.rs             GRID : dimensions validées, calcul de disposition (V0.2)
│   ├── grid_picker.rs      GRID : machine à états du sélecteur 8 × 8 (V0.2)
│   ├── slots.rs            occupation des cellules, prête pour la V0.3
│   ├── manager.rs          collection + ordre de superposition (pur, testé)
│   └── window.rs           HWND natif : classe, hit-test, peinture, entrées
├── desktop/
│   ├── integration.rs      ancrage Z-order au bureau, mode compatibilité
│   └── monitors.rs         écrans, repositionnement des containers inaccessibles
└── system/
    ├── icon.rs             icône NEST générée en code
    └── tray.rs             icône de la zone de notification
examples/probe.rs           sonde de validation runtime (non intrusive)
```

Les modules `rendering/`, `interaction/`, `storage/` et `settings/` de la structure
proposée seront créés quand ils auront du contenu (V0.2 à V0.4), pas avant.

Un seul thread UI, une seule boucle de messages, aucun timer permanent : NEST ne
travaille qu'en réponse à un message Windows.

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
coins arrondis. **V0.2 remplace ce rendu par Direct2D + DirectWrite**
(`D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT` pour les emojis couleur, séquences ZWJ) et
une surface à transparence par pixel.

## D7 — Dépendances

- `windows` **0.58** (figée volontairement : API stable et maîtrisée ; la 0.101 existe,
  une montée de version sera une décision isolée et testée).
- `tracing` + `tracing-subscriber` (fmt) : journal dans `%LOCALAPPDATA%\NEST\logs\nest.log`,
  plafonné à 1 Mio avec une génération précédente.
- Aucune autre dépendance. Aucune activité réseau.

## D9 — GRID : logique pure, UI mince

GRID (disposition interne, [GRID.md](GRID.md)) est intégrée au modèle existant
(`Container::grid`, `Container::slots`), sans branche architecturale parallèle.
Dimensions encapsulées dans `GridSize`, valide par construction (1..=8). Le calcul de
disposition, la gestion de l'excédent et le sélecteur sont des types purs testés ; la
popup Direct2D ne fera que relayer les événements et dessiner l'état. GRID ne touche
ni `desktop/`, ni le Z-order, ni la minimisation. Les modules GRID portent
temporairement `#![allow(dead_code)]`, à retirer quand l'UI V0.2 les utilisera
(marqueur `TODO(V0.2 UI)`).

## D8 — Instance unique

Mutex nommé `Local\NEST.SingleInstance` : une deuxième instance quitte immédiatement.
