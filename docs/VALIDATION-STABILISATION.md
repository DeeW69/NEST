# Validation — stabilisation du Desktop Engine (LOT 1 à LOT 7)

Date : 27/12/2026. Build validé : commit `18435bd`, `nest.exe` sha256
`1D30900B8A4F1FBB1566EA9A9D1927DDA94E3B89EEA9964B5AFA53222C019938` (`cargo build --locked
--release`, rustc 1.97.1). Le même hash est obtenu en recompilant ce commit.

## Environnement

| | PC-CLI01 (VMware Workstation) | N30N (poste de développement, T45 / T46) |
|---|---|---|
| Système | Windows 11 Entreprise (évaluation) 26200, français, shell **Explorer.exe** | Windows 11 26300, français, shell tiers |
| Écran | un seul, 1713 × 1006, barre des tâches en bas (zone de travail 1713 × 958) | 1920 × 1200 (zone de travail 1920 × 1148) |
| Compte | compte de test du domaine, session interactive | session de l'utilisateur, avec son autorisation |
| Données NEST | isolées dans le kit (`NEST_DATA_DIR`), canal de test `NEST_AUTOMATION=1` | instance de test isolée, à côté du NEST de l'utilisateur, qui n'a pas été touché |
| Office | absent (non installé, à la demande) | Word et Excel 16 |

Le Bureau de la VM ne contenait que les éléments créés par les tests (`NEST-Alpha`,
`NEST-Beta`, `NEST-test-1..3.txt`, `__JEUX`, dossiers de T42). Aucun fichier personnel,
aucune écriture dans le registre, aucune injection dans Explorer.

## Méthode

* **Interactions réelles** : souris et clavier envoyés par `SendInput` dans la session de
  la VM (glisser-déposer, clics, menus, touches, boîtes Windows). Elles passent par les
  mêmes chemins que celles d'un utilisateur (OLE, messages de fenêtre).
* **Vérifications automatiques** : état lu par le canal de test (`nestctl`), UI Automation,
  fenêtres Win32, fichiers et empreintes SHA-256.
* **Revue** : chaque capture d'écran a été examinée ; un test n'est PASS que si les
  vérifications et la revue le sont.
* **Actions faites par l'utilisateur** : déverrouillage (T15, T16), reconnexion (T17,
  T18). Verrouillage, veille, déconnexion et redémarrage ont été déclenchés par le script.

## Reproduction comparée des anomalies (R00)

Mêmes gestes, même VM, dossiers de données séparés, d'abord avec l'exécutable de la
campagne précédente (`e6dd23c`), puis avec le build validé.

| | e6dd23c | build validé |
|---|---|---|
| **A1** barre des tâches | fenêtre du bureau NEST = écran entier (0,0,1713,1006) ; barre recouverte et non topmost, dès l'activation | fenêtre = zone de travail (0,0,1713,958) ; barre visible, topmost, même bureau NEST au premier plan |
| **A2** pointeur tiré entre un container et un point lointain, bouton relâché au loin | icône projetée de (4,484) à (1486,484), d'autres icônes déplacées | dépôt annulé (`pointer jumped back and forth`), rien ne bouge |
| **A2 bis** pointeur déjà à 1487 px au premier point du glisser | icône déplacée | dépôt annulé (`first point … 1487 px from the press point`) |
| **A3** boîte Renommer | champ affichant « xt » | nom affiché depuis le début (`first_visible=0`) |
| **A4** Échap après un menu, puis touche Menu | rien ; `NEST.Main` garde le premier plan | menu de la sélection ouvert |

A1 : cause confirmée (fenêtre plein écran traitée comme application plein écran par
Windows). A2 : la reproduction montre qu'un pointeur déplacé par un tiers pendant le glisser
produit exactement le symptôme observé et que la protection l'annule ; elle ne prouve pas
à elle seule que l'intégration du pointeur de VMware en était la source (hypothèse la plus
probable, D19).

## Résultats

PC-CLI01 : 46 PASS, 2 SKIP (T45, T46 reportés sur N30N), 0 échec. N30N : T45 et T46
PASS avec Word et avec Excel, 0 échec.

| Test | Objet | Résultat |
|---|---|---|
| T00–T14 | préparation, démarrage, activation, ajout et retrait, positionnement libre, Win+D, Alt+Tab, maximisation, plein écran, menu Démarrer, redémarrage d'Explorer, arrêts normal et brutal, relance | PASS |
| T15 | verrouillage / déverrouillage | PASS |
| T16 | veille réelle et réveil | PASS |
| T17 | déconnexion / reconnexion | PASS |
| T18 | redémarrage complet de Windows | PASS |
| T19 | `__JEUX` créé par « Nouveau dossier » du menu NEST | PASS |
| T20–T23, T26 | `__JEUX` rangé dans GAMING, visible dans l'Explorateur et PowerShell, emplacement inchangé | PASS |
| T24 | Bloc-notes, Enregistrer sous : Bureau puis `__JEUX` (rangé dans GAMING) **sans saisir de chemin** | PASS |
| T25 | enregistrement réel dans `__JEUX`, puis réouverture par la boîte Ouvrir (même navigation) | PASS |
| T27–T30 | glisser, sélection rectangulaire, multiple, clavier | PASS |
| T31 | menus contextuels, rejoué en entier : focus après chaque Échap, Maj+F10, touche Menu (anomalie A4) | PASS (FAIL avec e6dd23c) |
| T32 | renommage F2 : début du nom visible (A3), nom pris refusé | PASS |
| T33 | Narrateur sur le bureau NEST | PASS |
| T34–T37 | désactivation, retrait, bureau Windows intégral, intégrité des fichiers | PASS |
| T38 | barre des tâches visible après l'activation (+ Win+D, plein écran) | PASS, un point non probant (voir limites) |
| T39 | barre des tâches visible après la relance de NEST | PASS |
| T40 | 100 dépôts réels vers deux containers en alternance + 100 retours sur le bureau | PASS : 100/100 ajoutés, 100/100 posés au point de lâcher (écart moyen 38 px, max 54), 0 déplacement inattendu |
| T41 | dépôt refusé (pointeur tiré, saut, Échap) | PASS : icône à sa place, rien ajouté, aucune autre icône déplacée |
| T42 | menu « Nouveau dossier » et Ctrl+Maj+N : vrai dossier dans le Bureau, à l'endroit du clic, sélectionné ; boîte annulée → « Nouveau dossier » ; second → « Nouveau dossier (2) », rien d'écrasé | PASS |
| T43 | aucune icône sous un container ; icône posée dessous affichée ailleurs et cliquable ; nouvel élément placé hors des containers ; container déplacé sur des icônes, puis ramené : icônes écartées puis revenues | PASS |
| T44 | container = liste UIA, éléments nommés et typés, position, sélection et Invoke par l'accessibilité, focus clavier au clic, flèches, touche Menu, Narrateur | PASS |
| T45, T46 | Word / DOCX | SKIP sur PC-CLI01 (Office absent) ; validés sur N30N, voir ci-dessous |
| **T45** (N30N) | Word puis Excel : `NEST-TEST-WORD` rangé dans un container de test (icône libre disparue), Enregistrer sous → Bureau → `NEST-TEST-WORD` **sans saisir de chemin**, enregistrement, fermeture, réouverture | PASS (DOCX 13 496 octets, XLSX 8 565 octets, contenu intact) |
| **T46** (N30N) | DOCX et XLSX rouverts après l'arrêt de NEST | PASS |

## Défauts trouvés pendant la validation

* **Clic dans un container sans focus clavier** (T44) : les containers refusent
  l'activation au clic (`MA_NOACTIVATE`) ; flèches, Entrée et touche Menu restaient sans
  effet après un clic. Corrigé dans `18435bd` : un clic dans la zone d'éléments donne le
  clavier au container (élément cliqué focalisé) sans changer le Z-order. Puis l'anneau de
  focus restait dessiné sur une case vidée par un glisser : corrigé dans le même commit.
* Défauts des scripts de test, corrigés et rejoués : navigation dans la boîte Windows
  (espace insécable dans « Adresse : », liste chargée en différé), saut de pointeur trop
  court dans T41, contrôles d'ouverture trompés par la restauration des onglets du
  Bloc-notes de Windows 11 (vérifiés par le journal NEST), commande de redémarrage mal
  transmise par `vmrun` (première tentative de T18 sans redémarrage réel).

## Limites

* **Changement de zone de travail** (T38) : la réduction temporaire de la zone de travail
  (`SPI_SETWORKAREA`, non enregistrée) n'a pas été appliquée par Windows, qui a gardé la
  zone de la barre des tâches. Le suivi d'un changement de zone n'est donc pas démontré
  sur PC-CLI01 ; il repose sur les tests unitaires et le code (D18).
* **Barre masquée automatiquement, barre sur un autre bord, plusieurs écrans** : non testés
  ; ils demandent de modifier un réglage enregistré d'Explorer ou la configuration de la
  VM. Couverts seulement par les tests unitaires (`layer_is_the_work_area_and_never_full_screen`).
* **Narrateur** : la parole n'est pas écoutée ; seul l'élément au focus UI Automation (ce
  que le Narrateur lit) est vérifié.
* **VMware** : la veille suspend la VM entière (réveil par VMware) ; les interactions sont
  simulées par `SendInput` dans la VM, pas par une main sur une souris physique.
* **Mode test** : avec `NEST_AUTOMATION=1`, les boîtes NEST ne prennent pas le premier
  plan ; les tests cliquent dans le champ avant de taper.
* DPI : un seul réglage (96 ppp) dans la VM.
* **N30N** : la boîte Office est pilotée par MSAA, UI Automation et ses messages, sans
  souris ni clavier, pour ne pas gêner le poste. La réouverture passe par COM, pas par la
  boîte « Ouvrir » ; cet aller-retour est couvert sur PC-CLI01 avec le Bloc-notes (T25). Le
  shell de N30N n'est pas Explorer. Excel était « sans licence », ce qui n'a pas empêché
  l'enregistrement.

## Preuves

Rapport détaillé du script (vérifications, notes, preuves par test) :
[validation/PC-CLI01-stabilisation.md](validation/PC-CLI01-stabilisation.md). Captures et
fichiers de travail : dans la VM, `C:\NEST-TEST\resultats\` ; essais intermédiaires
archivés dans `C:\NEST-TEST\campagne-lot7-essai1\` et `campagne-lot7-essai2\`, campagne
précédente dans `campagne-e6dd23c\`.

N30N : [validation/N30N-office.md](validation/N30N-office.md) (méthode, essais, rapport brut,
empreintes). Le dossier de test `NEST-TEST-WORD` et ses deux fichiers ont été supprimés
du Bureau de N30N après la validation, à la demande de l'utilisateur.
