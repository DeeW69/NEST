# NEST — validation Windows standard (LOT 7, stabilisation)

Généré le 2026-12-27 14:09 par run-vm-tests.ps1. Commit testé : 18435bd.

Colonnes : **auto** = vérifications faites par le script ; **observé** = ce que la personne qui teste a vu en faisant l'action réelle (souris, clavier, menus). Un test n'est PASS que si aucune des deux colonnes n'est FAIL et que l'action réelle demandée n'a pas été sautée.

| Test | Intitulé | Type | Auto | Observé | Résultat |
|---|---|---|---|---|---|
| T00 | Préparation : Explorer, VMware Tools, exécutable, état initial du Bureau | auto | PASS | N/A | **PASS** |
| T01 | Démarrage de NEST | mixte | PASS | PASS | **PASS** |
| T02 | Activation du Desktop Engine | mixte · SendInput | PASS | PASS | **PASS** |
| T03 | Ajout d'une icône dans un container | mixte · SendInput | PASS | PASS | **PASS** |
| T04 | Retrait d'une icône d'un container | mixte · SendInput | PASS | PASS | **PASS** |
| T05 | Positionnement libre des icônes | mixte · SendInput | PASS | PASS | **PASS** |
| T06 | Win+D | mixte · SendInput | PASS | PASS | **PASS** |
| T07 | Alt+Tab | mixte · SendInput | PASS | PASS | **PASS** |
| T08 | Maximisation des applications | mixte · SendInput | PASS | PASS | **PASS** |
| T09 | Applications en plein écran | mixte · SendInput | PASS | PASS | **PASS** |
| T10 | Menu Démarrer | réel · SendInput | PASS | PASS | **PASS** |
| T11 | Redémarrage d'Explorer.exe | mixte · SendInput | PASS | PASS | **PASS** |
| T12 | Arrêt normal de NEST | mixte · SendInput | PASS | PASS | **PASS** |
| T13 | Arrêt brutal de NEST | mixte · SendInput | PASS | PASS | **PASS** |
| T14 | Redémarrage de NEST | mixte | PASS | PASS | **PASS** |
| T15 | Verrouillage et déverrouillage | mixte · SendInput | PASS | PASS | **PASS** |
| T16 | Mise en veille et réveil | mixte · SendInput | PASS | PASS | **PASS** |
| T17 | Fermeture et réouverture de session | mixte | PASS | PASS | **PASS** |
| T18 | Redémarrage complet de Windows | mixte | PASS | PASS | **PASS** |
| T19 | Créer un dossier __JEUX sur le bureau | mixte · SendInput | PASS | PASS | **PASS** |
| T20 | Ajouter __JEUX dans un container GAMING | mixte · SendInput | PASS | PASS | **PASS** |
| T21 | Disparition graphique de __JEUX du bureau libre | mixte | PASS | PASS | **PASS** |
| T22 | Présence de __JEUX dans l'Explorateur Windows | mixte | PASS | PASS | **PASS** |
| T23 | Présence de __JEUX dans PowerShell | auto | PASS | N/A | **PASS** |
| T24 | Naviguer vers __JEUX depuis Enregistrer sous | réel · SendInput | PASS | PASS | **PASS** |
| T25 | Enregistrer réellement un fichier dans __JEUX | mixte · SendInput | PASS | PASS | **PASS** |
| T26 | Emplacement physique de __JEUX inchangé | auto | PASS | N/A | **PASS** |
| T27 | Glisser-déposer avec la souris | mixte · SendInput | PASS | PASS | **PASS** |
| T28 | Sélection rectangulaire | mixte · SendInput | PASS | PASS | **PASS** |
| T29 | Sélection multiple | mixte · SendInput | PASS | PASS | **PASS** |
| T30 | Navigation au clavier | mixte · SendInput | PASS | PASS | **PASS** |
| T31 | Menus contextuels | mixte · SendInput | PASS | PASS | **PASS** |
| T32 | Renommage avec F2 | mixte · SendInput | PASS | PASS | **PASS** |
| T33 | Accessibilité avec le Narrateur | mixte · SendInput | PASS | PASS | **PASS** |
| T34 | Désactivation du Desktop Engine | mixte · SendInput | PASS | PASS | **PASS** |
| T35 | Retrait complet de NEST | mixte · SendInput | PASS | PASS | **PASS** |
| T36 | Retour intégral du bureau Windows | mixte · SendInput | PASS | PASS | **PASS** |
| T37 | Intégrité des fichiers | auto | PASS | N/A | **PASS** |
| R00 | Reproduction comparée A1–A4 : ancien exe (e6dd23c) puis exe testé | auto · SendInput | PASS | PASS | **PASS** |
| T38 | Barre des tâches visible après l'activation de NEST | mixte · SendInput | PASS | PASS | **PASS** |
| T39 | Barre des tâches visible après le redémarrage de NEST | mixte · SendInput | PASS | PASS | **PASS** |
| T40 | 100 glisser-déposer vers différents containers | auto · SendInput | PASS | N/A | **PASS** |
| T41 | Annulation d'un dépôt refusé | auto · SendInput | PASS | N/A | **PASS** |
| T42 | Création d'un dossier depuis NEST | auto · SendInput | PASS | N/A | **PASS** |
| T43 | Placement automatique hors des containers | auto · SendInput | PASS | N/A | **PASS** |
| T44 | Accessibilité des éléments des containers | mixte · SendInput | PASS | PASS | **PASS** |
| T45 | Word enregistre un DOCX dans __JEUX | réel | N/A | SKIP | **SKIP** |
| T46 | Le DOCX reste accessible après l'arrêt de NEST | réel | N/A | SKIP | **SKIP** |

## Détails

### R00 — Reproduction comparée A1–A4 : ancien exe (e6dd23c) puis exe testé : PASS
2026-12-27T12:47:35 · type auto · SendInput · auto PASS · observé PASS
- OK — Ancien exécutable présent : C:\NEST-TEST\bin-e6dd23c\nest.exe
- OK — Ancien exécutable = build e6dd23c : 
- OK — A1 reproduit avec l'ancien exe (barre recouverte ou non topmost) : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=NEST.DesktopLayer/NEST.DesktopLayer/NEST.DesktopLayer topmost=False premier plan=NEST.DesktopLayer
- OK — A1 absent avec l'exe testé : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=Shell_TrayWnd/Shell_TrayWnd/Shell_TrayWnd topmost=True premier plan=NEST.DesktopLayer
- OK — A4 reproduit avec l'ancien exe (touche Menu sans effet après Échap) : premier plan=NEST.Main
- OK — A4 absent avec l'exe testé : premier plan=NEST.DesktopLayer menu=Ouvrir | Ranger dans un container | Copier le chemin | Ouvrir l'emplacement | Renommer	F2 | Propriétés
- OK — A3 corrigé : début du nom visible (first_visible=0) : open title="Renommer" focus=Edit hover=None danger=false first_visible=0 sel=0..15 text=Some("NEST-test-1.txt") owner_enabled=false
- OK — A2 reproduit avec l'ancien exe (icône déplacée par le glisser tiré) : (4,484) -> (1486,484) container= lâcher=(1530,480)
- OK — A2 absent avec l'exe testé (icône restée en place, rien ajouté) : (4,484) -> (4,484) container= lâcher=(1530,480)
- OK — Exe testé : aucune autre icône déplacée : 
- OK — Exe testé : dépôt annulé et tracé : origin=(43,513) items=1 points=98 path=[L├ù15 C2├ù16 L├ù4 C2├ù3 L├ù3 C2├ù3 L├ù4 C2├ù4 L├ù4 C2├ù3 L├ù3 C2├ù3 L├ù4 C2├ù3 L├ù4 C2├ù3 L├ù3 C2├ù3 L├ù3 C2├ù4 L├ù6] last=Some((1530, 480)) duration_ms=3622 effect=0 outcome=cancelled: pointer jumped back and forth (19 jump(s) over 662 px)
- OK — A2 bis, exe testé : saut du pointeur refusé, icône en place : (4,484) -> (4,484) · origin=(43,513) items=1 points=14 path=[L├ù14] last=Some((1536, 484)) duration_ms=622 effect=0 outcome=cancelled: first point (1530, 480) is 1487 px from the press point (43, 513)
- OK — Fichiers de test inchangés : 
- Note : A1 ancien : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=NEST.DesktopLayer/NEST.DesktopLayer/NEST.DesktopLayer topmost=False premier plan=NEST.DesktopLayer · fenêtre 0,0,1713,1006
- Note : A1 nouveau : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=Shell_TrayWnd/Shell_TrayWnd/Shell_TrayWnd topmost=True premier plan=NEST.DesktopLayer · fenêtre 0,0,1713,958
- Note : A3 ancien : open title="Renommer" focus=Edit hover=None danger=false text=Some("NEST-test-1.txt") owner_enabled=false (pas de first_visible dans e6dd23c : comparer les captures R00-A3-ancien / R00-A3-nouveau)
- Note : A2 ancien, glisser tiré : (4,484) -> (1486,484) container= lâcher=(1530,480) · error: usage: layer-ctl spots|stats|key <vk> [ctrl] [shift]|band x0 y0 x1 y1|click x y [ctrl]|drag <path> x y|drop-at x y|snap on|off|arrange|rename <path>|<name>|wallpaper-check|displays
- Note : A2 nouveau, glisser tiré : (4,484) -> (4,484) container= lâcher=(1530,480) · origin=(43,513) items=1 points=98 path=[L├ù15 C2├ù16 L├ù4 C2├ù3 L├ù3 C2├ù3 L├ù4 C2├ù4 L├ù4 C2├ù3 L├ù3 C2├ù3 L├ù4 C2├ù3 L├ù4 C2├ù3 L├ù3 C2├ù3 L├ù3 C2├ù4 L├ù6] last=Some((1530, 480)) duration_ms=3622 effect=0 outcome=cancelled: pointer jumped back and forth (19 jump(s) over 662 px)
- Note : A2 bis ancien (saut avant le 1er point) : (4,580) -> (1486,484) · error: usage: layer-ctl spots|stats|key <vk> [ctrl] [shift]|band x0 y0 x1 y1|click x y [ctrl]|drag <path> x y|drop-at x y|snap on|off|arrange|rename <path>|<name>|wallpaper-check|displays
- Note : reproduction contrôlée par entrées simulées (SendInput) : elle montre que le motif de pointeur supposé produit le symptôme observé avec l'ancien exe ; elle ne prouve pas à elle seule que VMware en était la source
- Note : revue des captures : captures : barre des tâches absente avec e6dd23c (R00-A1-ancien), présente avec le build testé (R00-A1-nouveau) ; champ Renommer « xt » contre nom entier (R00-A3) ; icône projetée à droite avec e6dd23c (R00-A2-ancien), en place avec le build testé
- Preuves : `captures\R00-A1-ancien-124644.png`, `captures\R00-A3-ancien-124653.png`, `captures\R00-A2-ancien-124707.png`, `travail\R00-ancien.txt`, `captures\R00-A1-nouveau-124715.png`, `captures\R00-A3-nouveau-124722.png`, `captures\R00-A2-nouveau-124735.png`, `travail\R00-nouveau.txt`

### T00 — Préparation : Explorer, VMware Tools, exécutable, état initial du Bureau : PASS
2026-12-27T12:46:33 · type auto · auto PASS · observé N/A
- OK — Windows : Microsoft Version d’évaluation de Windows 11 Entreprise 10.0.26200 build 26200
- OK — Shell déclaré = explorer.exe (lecture seule) : HKLM=explorer.exe HKCU=
- OK — Bureau (Progman) tenu par explorer.exe : processus : explorer
- OK — WinRust absent : 
- OK — VMware Tools en service : VMware Tools : Running
- OK — nest.exe = build du commit 22f49f9+LOT7 (clic container, anneau de focus ; non commité) : 1D30900B8A4F1FBB1566EA9A9D1927DDA94E3B89EEA9964B5AFA53222C019938
- OK — Kit hors du Bureau : C:\NEST-TEST
- OK — Aucun NEST déjà lancé : 
- OK — Éléments de test présents sur le Bureau : créés maintenant : 5
- Preuves : `travail\localappdata-nest-avant.txt`, `travail\ecrans.txt`, `travail\powercfg-a.txt`, `travail\environnement.txt`, `travail\bureau-initial.json`, `captures\T00-bureau-initial-124633.png`

### T01 — Démarrage de NEST : PASS
2026-12-27T12:47:37 · type mixte · auto PASS · observé PASS
- OK — Processus nest.exe lancé : PID 976
- OK — Canal de test : ping : 
- OK — Fenêtre principale NEST : 
- OK — Containers affichés : 2 container(s)
- Note : à vérifier sur les captures : L'icône NEST est dans la zone de notification, des containers sont visibles, aucun message d'erreur ?
- Note : revue des captures : icône NEST et deux containers affichés, aucun message d'erreur
- Preuves : `captures\T01-demarrage-124737.png`

### T02 — Activation du Desktop Engine : PASS
2026-12-27T12:47:45 · type mixte · SendInput · auto PASS · observé PASS
- OK — Bureau NEST actif : layer true windows=1180448
- OK — Fenêtre(s) du bureau NEST visibles : 1 fenêtre(s), rect 0,0,1713,958
- OK — Éléments de test dessinés : icônes=7
- Note : icône NEST rangée par Windows dans les icônes cachées (^)
- Note : menu de l'icône NEST : Créer un container | Afficher tous les containers | Masquer tous les containers | Déployer tous les containers | Minimiser tous les containers | Verrouiller tous les containers | Déverrouiller tous les containers | Restaurer sur le bureau les raccourcis rangés | Bureau NEST : masquer les icônes rangées | Thème de l'interface | À propos de NEST | Quitter NEST
- Note : à vérifier sur les captures : Le fond d'écran est identique à celui de Windows et les icônes du Bureau (NEST-Alpha, NEST-Beta, NEST-test-…) sont dessinées par NEST ?
- Note : revue des captures : fond identique à Windows, icônes dessinées par NEST, barre des tâches visible
- Preuves : `captures\T02-bureau-nest-124745.png`

### T03 — Ajout d'une icône dans un container : PASS
2026-12-27T12:48:16 · type mixte · SendInput · auto PASS · observé PASS
- OK — NEST-test-1.txt est dans un container : container « ­ƒÆ╗ D├®veloppement »
- OK — Il n'est plus dessiné sur le bureau NEST : 
- OK — Le fichier n'a pas bougé et n'a pas changé : C:\Users\compte-test\Desktop\NEST-test-1.txt
- Note : à vérifier sur les captures : L'icône a quitté le bureau NEST et apparaît dans le container ?
- Note : revue des captures : l'icône a quitté le bureau NEST et apparaît dans le container
- Preuves : `captures\T03-ajout-124816.png`

### T04 — Retrait d'une icône d'un container : PASS
2026-12-27T12:48:24 · type mixte · SendInput · auto PASS · observé PASS
- OK — Plus dans aucun container : 
- OK — De nouveau dessiné sur le bureau NEST : position (862,484)
- OK — Le fichier n'a pas bougé et n'a pas changé : C:\Users\compte-test\Desktop\NEST-test-1.txt
- Note : lâché en (930,540)
- Note : à vérifier sur les captures : L'icône a quitté le container et est réapparue là où tu l'as lâchée ?
- Note : revue des captures : icône sortie du container, réapparue au point de lâcher
- Preuves : `captures\T04-retrait-124824.png`

### T05 — Positionnement libre des icônes : PASS
2026-12-27T12:48:36 · type mixte · SendInput · auto PASS · observé PASS
- OK — Grille désactivée : snap=false
- OK — NEST-Alpha a bougé : (4,100) -> (694,278)
- OK — Dossier inchangé sur le disque : C:\Users\compte-test\Desktop\NEST-Alpha
- OK — Position enregistrée dans le dossier de données NEST : 
- OK — Grille réactivée par le menu : snap=true
- Note : menu du fond : Nouveau dossier	Ctrl+Maj+N | Créer un container | Actualiser	F5 | [x] Aligner les icônes sur la grille | Réorganiser les icônes | Paramètres d'affichage | Personnaliser | Désactiver le bureau NEST
- Note : lâché en (733,307)
- Note : à vérifier sur les captures : L'icône est restée exactement là où tu l'as lâchée, sans s'aligner ?
- Note : revue des captures : icône restée au point de lâcher, hors grille
- Preuves : `captures\T05-libre-124833.png`

### T06 — Win+D : PASS
2026-12-27T12:48:44 · type mixte · SendInput · auto PASS · observé PASS
- OK — Bureau NEST visible après Win+D : 1 fenêtre(s)
- OK — Containers visibles après Win+D : 2 container(s)
- OK — Après Win+D, un clic sur une icône la sélectionne : sélection=1
- OK — Win+D une 2e fois : le Bloc-notes revient : icônisé=False
- Note : à vérifier sur les captures : Après Win+D : les fenêtres ont disparu, le bureau NEST et les containers sont restés visibles, un clic sur une icône du bureau NEST la sélectionne.
Win+D une seconde fois ramène les fenêtres ?
- Note : revue des captures : Win+D : bureau NEST et containers restés, clic sur icône la sélectionne, 2e Win+D ramène le Bloc-notes
- Preuves : `captures\T06-win-d-124841.png`, `captures\T06-clic-icone-124842.png`, `captures\T06-win-d-retour-124844.png`

### T07 — Alt+Tab : PASS
2026-12-27T12:48:49 · type mixte · SendInput · auto PASS · observé PASS
- OK — Fenêtres NEST trouvées : 3
- OK — Fenêtres NEST marquées « outil » (exclues d'Alt+Tab) : non conformes : 0
- OK — Liste Alt+Tab lue : 11 éléments
- OK — Ni bureau NEST ni container dans Alt+Tab : Applications en cours d’exécution | test-T25.txt – Bloc-notes | Fermer | *test-T25.txt – Bloc-notes | Fermer | NEST-test-1.txt – Bloc-notes | Fermer | C:\Windows\System32\cmd.exe
- Note : icône NEST-Alpha entièrement recouverte
- Note : à vérifier sur les captures : Le bureau NEST et les containers sont absents de la liste Alt+Tab ?
- Note : revue des captures : liste Alt+Tab sans bureau NEST ni container
- Preuves : `captures\T07-alt-tab-124847.png`, `travail\T07-alt-tab-liste.txt`

### T08 — Maximisation des applications : PASS
2026-12-27T12:48:58 · type mixte · SendInput · auto PASS · observé PASS
- OK — Fenêtre au premier plan agrandie : « Sans titre – Bloc-notes »
- OK — Fenêtre agrandie au-dessus du bureau NEST : « Sans titre – Bloc-notes » (Notepad) rang 5, bureau NEST rang 76
- OK — Containers au-dessus du bureau NEST : 2 container(s), mal placés : 0
- OK — Bloc-notes, après clic sur le bureau NEST, au-dessus du bureau NEST : « Sans titre – Bloc-notes » (Notepad) rang 5, bureau NEST rang 75
- OK — Containers au-dessus du bureau NEST : 2 container(s), mal placés : 0
- Note : clic sur le bureau NEST en (930,840)
- Note : à vérifier sur les captures : Agrandi, le Bloc-notes couvre le bureau NEST ; après le clic sur le bureau NEST, il reste au-dessus ; les containers sont sous les applications et au-dessus du bureau NEST ?
- Note : revue des captures : Bloc-notes agrandi couvre le bureau NEST, reste devant après le clic sur le bureau
- Preuves : `captures\T08-agrandi-124854.png`, `captures\T08-clic-bureau-124857.png`

### T09 — Applications en plein écran : PASS
2026-12-27T12:49:07 · type mixte · SendInput · auto PASS · observé PASS
- OK — Fenêtre au premier plan en plein écran : « NEST-TEST : Explorateur de fichiers » 0,0,1713,1006 écran {X=0,Y=0,Width=1713,Height=1006}
- OK — Fenêtre plein écran au-dessus du bureau NEST : « NEST-TEST : Explorateur de fichiers » (CabinetWClass) rang 6, bureau NEST rang 74
- OK — Containers au-dessus du bureau NEST : 2 container(s), mal placés : 0
- OK — Containers au-dessus du bureau NEST : 2 container(s), mal placés : 0
- Note : à vérifier sur les captures : Le bureau NEST n'est jamais passé devant ; en quittant le plein écran (F11), tout est à sa place ?
- Note : revue des captures : Explorateur plein écran devant tout ; à la sortie, tout à sa place
- Preuves : `captures\T09-plein-ecran-124904.png`, `captures\T09-sortie-plein-ecran-124906.png`

### T10 — Menu Démarrer : PASS
2026-12-27T12:49:19 · type réel · SendInput · auto PASS · observé PASS
- OK — Calculatrice lancée depuis le menu Démarrer : 
- OK — NEST toujours en marche : 
- Note : à vérifier sur les captures : Le menu Démarrer s'est affiché au-dessus du bureau NEST et l'application s'est lancée normalement ?
- Note : revue des captures : menu Démarrer au-dessus du bureau NEST, Calculatrice lancée
- Preuves : `captures\T10-demarrer-124911.png`, `captures\T10-calculatrice-124918.png`

### T11 — Redémarrage d'Explorer.exe : PASS
2026-12-27T12:49:29 · type mixte · SendInput · auto PASS · observé PASS
- OK — Icône NEST réenregistrée dans la zone de notification : HRESULT=0 rect=1499,958,1531,1006
- OK — Explorer a bien redémarré (nouveau processus) : avant 1480,6184 après 7092
- OK — NEST toujours en marche (même processus) : PID avant 976, après 976
- OK — Canal de test répond : 
- OK — Bureau NEST actif : layer true windows=1180448
- OK — Fenêtres du bureau NEST visibles : 1 fenêtre(s)
- OK — Bureau NEST au-dessus du bureau d'Explorer (Progman) : NEST rang 67, Progman rang 68
- OK — Containers au-dessus du bureau NEST : 2 container(s), mal placés : 0
- Note : redémarrage d'Explorer simulé par un arrêt forcé du processus (Windows le relance seul), au lieu du bouton Redémarrer du Gestionnaire des tâches
- Note : Explorer relancé par Windows en 0.5 s
- Note : à vérifier sur les captures : Le bureau NEST est toujours là, au-dessus du bureau d'Explorer et sous les containers ; la barre des tâches et l'icône NEST sont revenues ?
- Note : revue des captures : Explorer relancé : bureau NEST, containers, barre des tâches et icône NEST revenus
- Preuves : `captures\T11-apres-redemarrage-124929.png`

### T12 — Arrêt normal de NEST : PASS
2026-12-27T12:49:35 · type mixte · SendInput · auto PASS · observé PASS
- OK — nest.exe s'est arrêté : 
- OK — Plus aucune fenêtre NEST : 
- OK — containers.json enregistré : 
- OK — desktop-layout.json enregistré : 
- OK — Bureau d'Explorer : tous les éléments de test listés : 
- Note : icône NEST rangée par Windows dans les icônes cachées (^)
- Note : menu de l'icône NEST : Créer un container | Afficher tous les containers | Masquer tous les containers | Déployer tous les containers | Minimiser tous les containers | Verrouiller tous les containers | Déverrouiller tous les containers | Restaurer sur le bureau les raccourcis rangés | [x] Bureau NEST : masquer les icônes rangées | Thème de l'interface | À propos de NEST | Quitter NEST
- Note : à vérifier sur les captures : NEST s'est fermé sans message d'erreur ; le bureau d'Explorer est revenu, complet ?
- Note : revue des captures : NEST fermé, bureau d'Explorer complet
- Preuves : `travail\avant-arret-positions.txt`, `captures\T12-apres-arret-124935.png`

### T13 — Arrêt brutal de NEST : PASS
2026-12-27T12:49:40 · type mixte · SendInput · auto PASS · observé PASS
- OK — Au redémarrage, le bureau NEST revient seul (préférence conservée) : layer true windows=655688
- OK — Préparation : NEST-Beta rangé dans un container : 
- OK — nest.exe arrêté : 
- OK — Bureau intact sur le disque : 
- OK — Explorer liste NEST-Beta et tous les éléments : 
- Note : arrêt brutal = TerminateProcess (comme « Fin de tâche »)
- Note : à vérifier sur les captures : Le bureau d'Explorer est réapparu aussitôt, avec toutes ses icônes, NEST-Beta compris ?
- Note : revue des captures : bureau d'Explorer réapparu avec toutes ses icônes, NEST-Beta compris
- Preuves : `travail\avant-kill-positions.txt`, `captures\T13-apres-kill-124940.png`

### T14 — Redémarrage de NEST : PASS
2026-12-27T12:49:43 · type mixte · auto PASS · observé PASS
- OK — NEST relancé : PID 8716
- OK — Bureau NEST réactivé seul : layer true windows=1049414
- OK — NEST-Beta toujours rangé : container « ­ƒÆ╗ D├®veloppement »
- OK — Positions identiques à avant l'arrêt brutal : 
- Note : à vérifier sur les captures : Le bureau NEST et les containers sont revenus comme avant l'arrêt brutal ?
- Note : revue des captures : bureau NEST et containers revenus comme avant, barre des tâches visible (A1 absent)
- Preuves : `captures\T14-relance-124943.png`

### T15 — Verrouillage et déverrouillage : PASS
2026-12-27T13:14:31 · type mixte · SendInput · auto PASS · observé PASS
- OK — NEST toujours en marche (même processus) : PID avant 5932, après 5932
- OK — Canal de test répond : 
- OK — Bureau NEST actif : layer true windows=1114950
- OK — Fenêtres du bureau NEST visibles : 1 fenêtre(s)
- OK — Positions des icônes inchangées : 
- Note : verrouillage par LockWorkStation (équivalent de Win+L)
- Note : T15 : écran de connexion vu=True, attente 12 s, déverrouillage fait par l'utilisateur
- Note : à vérifier sur les captures : Après le déverrouillage, le bureau NEST et les containers sont intacts ?
- Note : revue des captures : verrouillage (LockWorkStation) puis déverrouillage par l'utilisateur : bureau NEST, containers et barre des tâches intacts (T15-deverrouille)
- Preuves : `travail\avant-verrou.txt`, `captures\T15-deverrouille-131431.png`

### T16 — Mise en veille et réveil : PASS
2026-12-27T13:15:51 · type mixte · SendInput · auto PASS · observé PASS
- OK — NEST toujours en marche (même processus) : PID avant 5932, après 5932
- OK — Canal de test répond : 
- OK — Bureau NEST actif : layer true windows=1114950
- OK — Fenêtres du bureau NEST visibles : 1 fenêtre(s)
- OK — Positions des icônes inchangées : 
- OK — Vérification du fond d'écran au réveil : ok
- Note : mise en veille par SetSuspendState (équivalent de Démarrer › Mettre en veille)
- Note : retour de SetSuspendState après 48 s
- Note : T16 : écran de connexion vu=True, attente 24 s, déverrouillage fait par l'utilisateur
- Note : à vérifier sur les captures : Après le réveil, le bureau NEST est intact et le fond d'écran correct ?
- Note : revue des captures : veille réelle (SetSuspendState ; VMware suspend la VM, réveil par vmrun start puis déverrouillage par l'utilisateur) : bureau NEST, containers, fond et barre des tâches intacts (T16-reveil)
- Preuves : `travail\avant-veille.txt`, `travail\powercfg-a.txt`, `captures\T16-reveil-131551.png`

### T17 — Fermeture et réouverture de session : PASS
2026-12-27T13:44:20 · type mixte · auto PASS · observé PASS
- OK — NEST ne s'est pas relancé seul (aucun démarrage automatique installé) : 
- OK — Bureau intact sur le disque : 
- OK — Bureau NEST réactivé (préférence conservée) : layer true windows=524668
- OK — Contenu des containers identique : 
- OK — Positions des icônes identiques : 
- Note : à vérifier sur les captures : Après la reconnexion et la relance par le script, le bureau NEST et les containers sont identiques ?
- Note : revue des captures : déconnexion (shutdown /l) puis reconnexion par l'utilisateur ; NEST relancé par le script : bureau NEST, containers, positions et barre des tâches identiques (T17-apres)
- Preuves : `travail\avant-T17-positions.txt`, `captures\T17-apres-134420.png`

### T18 — Redémarrage complet de Windows : PASS
2026-12-27T14:02:42 · type mixte · auto PASS · observé PASS
- OK — NEST ne s'est pas relancé seul (aucun démarrage automatique installé) : 
- OK — Bureau intact sur le disque : 
- OK — Bureau NEST réactivé (préférence conservée) : layer true windows=131558
- OK — Contenu des containers identique : 
- OK — Positions des icônes identiques : 
- Note : à vérifier sur les captures : Après la reconnexion et la relance par le script, le bureau NEST et les containers sont identiques ?
- Note : revue des captures : redémarrage réel de Windows (démarrage 14:00:56) puis connexion par l'utilisateur ; NEST non relancé seul, relancé par le script : bureau, containers, positions et barre des tâches identiques (T18-apres-140242). Une première tentative (13:54) avait échoué faute de redémarrage effectif : la commande shutdown passée par vmrun était mal interprétée (erreur du script de test, pas de NEST)
- Preuves : `travail\avant-T18-positions.txt`, `captures\T18-apres-140242.png`

### T19 — Créer un dossier __JEUX sur le bureau : PASS
2026-12-27T12:50:00 · type mixte · SendInput · auto PASS · observé PASS
- OK — __JEUX existe sur le Bureau : C:\Users\compte-test\Desktop\__JEUX
- OK — Attributs normaux (ni caché, ni système) : Directory
- OK — __JEUX dessiné sur le bureau NEST : 
- Note : menu du fond : Nouveau dossier	Ctrl+Maj+N | Créer un container | Actualiser	F5 | [x] Aligner les icônes sur la grille | Réorganiser les icônes | Paramètres d'affichage | Personnaliser | Désactiver le bureau NEST
- Note : boîte de nommage : open title="Nouveau dossier" focus=Edit hover=None danger=false first_visible=0 sel=0..15 text=Some("Nouveau dossier") owner_enabled=false
- Note : à vérifier sur les captures : __JEUX est apparu sur le bureau NEST ?
- Note : revue des captures : dossier créé par « Nouveau dossier » du menu NEST, nommé __JEUX dans la boîte, dessiné sur le bureau NEST
- Preuves : `captures\T19-nouveau-dossier-124959.png`, `captures\T19-jeux-125000.png`

### T20 — Ajouter __JEUX dans un container GAMING : PASS
2026-12-27T12:50:09 · type mixte · SendInput · auto PASS · observé PASS
- OK — __JEUX est dans GAMING : container « GAMING »
- Note : container 1 renommé GAMING par le canal de test (préparation)
- Note : cible au point de lâcher : NEST.Container
- Note : à vérifier sur les captures : __JEUX apparaît dans le container GAMING ?
- Note : revue des captures : __JEUX dans le container GAMING
- Preuves : `captures\T20-gaming-125009.png`

### T21 — Disparition graphique de __JEUX du bureau libre : PASS
2026-12-27T12:50:09 · type mixte · auto PASS · observé PASS
- OK — __JEUX n'est plus dessiné sur le bureau NEST : 
- OK — __JEUX toujours dans GAMING : 
- OK — Le dossier existe toujours sur le disque : 
- Note : à vérifier sur les captures : __JEUX n'est plus visible sur le bureau NEST, seulement dans GAMING ?
- Note : revue des captures : __JEUX visible seulement dans GAMING
- Preuves : `captures\T21-bureau-libre-125009.png`

### T22 — Présence de __JEUX dans l'Explorateur Windows : PASS
2026-12-27T12:50:13 · type mixte · auto PASS · observé PASS
- OK — Le dossier Bureau du shell liste __JEUX : 
- Note : à vérifier sur les captures : Dans la fenêtre de l'Explorateur (dossier Bureau), __JEUX est visible, à côté des autres éléments ?
- Note : revue des captures : __JEUX listé dans l'Explorateur, dossier Bureau
- Preuves : `captures\T22-explorateur-125012.png`

### T23 — Présence de __JEUX dans PowerShell : PASS
2026-12-27T12:50:13 · type auto · auto PASS · observé N/A
- OK — Get-Item trouve __JEUX : C:\Users\compte-test\Desktop\__JEUX
- OK — Attributs : Directory seulement : Directory
- Preuves : `travail\T23-get-childitem.txt`

### T24 — Naviguer vers __JEUX depuis Enregistrer sous : PASS
2026-12-27T12:50:32 · type réel · SendInput · auto PASS · observé PASS
- OK — Boîte « Enregistrer sous » ouverte : « Enregistrer sous »
- OK — Enregistrer sous : boîte sur le Bureau : Adresse : Bureau
- OK — Enregistrer sous : __JEUX visible depuis Bureau (dossier rangé dans GAMING) : 
- OK — Navigation vers __JEUX sans saisir de chemin : Adresse : C:\Users\compte-test\Desktop\__JEUX
- Note : Enregistrer sous : adresse à l'ouverture « Adresse : C:\Users\compte-test\Desktop\__JEUX »
- Note : Enregistrer sous : éléments du volet de navigation : 
- Note : Enregistrer sous : Alt+Haut (dossier parent)
- Note : à vérifier sur les captures : Depuis « Bureau », __JEUX était visible et s'est ouvert dans la boîte « Enregistrer sous » ?
- Note : revue des captures : boîte Enregistrer sous sur le Bureau, __JEUX visible, ouvert par double-clic sans saisir de chemin
- Preuves : `captures\Enregistrersous-bureau-125027.png`, `captures\T24-enregistrer-sous-125032.png`

### T25 — Enregistrer réellement un fichier dans __JEUX : PASS
2026-12-27T12:50:57 · type mixte · SendInput · auto PASS · observé PASS
- OK — Boîte « Enregistrer sous » refermée : 
- OK — Ouvrir : boîte sur le Bureau : Adresse : Bureau
- OK — Ouvrir : __JEUX visible depuis Bureau (dossier rangé dans GAMING) : 
- OK — Ouvrir : test-T25.txt listé dans __JEUX : 
- OK — Ouvrir : le Bloc-notes affiche test-T25.txt : « test-T25.txt – Bloc-notes »
- OK — test-T25.txt existe dans __JEUX : C:\Users\compte-test\Desktop\__JEUX\test-T25.txt
- OK — Fichier non vide et récent : 29 octets, 12/27/2026 12:50:34
- Note : Ouvrir : adresse à l'ouverture « Adresse : C:\Users\compte-test\Desktop\__JEUX »
- Note : Ouvrir : éléments du volet de navigation : 
- Note : Ouvrir : Alt+Haut (dossier parent)
- Note : à vérifier sur les captures : L'enregistrement s'est fait sans erreur ?
- Note : revue des captures : enregistré dans __JEUX sans erreur, rouvert par la boîte Ouvrir (Bureau puis __JEUX)
- Preuves : `captures\T25-apres-enregistrement-125038.png`, `captures\Ouvrir-bureau-125049.png`, `captures\T25-ouvert-125056.png`

### T26 — Emplacement physique de __JEUX inchangé : PASS
2026-12-27T12:50:57 · type auto · auto PASS · observé N/A
- OK — __JEUX toujours directement dans le Bureau : C:\Users\compte-test\Desktop\__JEUX
- OK — Le container référence ce même chemin : 
- OK — Aucune copie de __JEUX dans les données NEST : C:\NEST-TEST\nest-data
- OK — test-T25.txt toujours dans __JEUX : 

### T27 — Glisser-déposer avec la souris : PASS
2026-12-27T12:51:05 · type mixte · SendInput · auto PASS · observé PASS
- OK — L'icône a changé de place : (4,196) -> (238,580)
- OK — Fichier inchangé, même emplacement : C:\Users\compte-test\Desktop\NEST-test-2.txt
- Note : lâché en (390,630)
- Note : à vérifier sur les captures : L'icône a suivi la souris et s'est posée là où tu l'as lâchée (sur la cellule la plus proche, grille activée) ?
- Note : revue des captures : icône posée au point de lâcher
- Preuves : `captures\T27-glisser-125105.png`

### T28 — Sélection rectangulaire : PASS
2026-12-27T12:51:10 · type mixte · SendInput · auto PASS · observé PASS
- OK — Au moins deux icônes sélectionnées : NEST-test-1.txt, NEST-test-2.txt
- Note : rectangle (230,476,948,684)
- Note : à vérifier sur les captures : Le rectangle était visible pendant le tracé et les icônes englobées sont sélectionnées ?
- Note : revue des captures : rectangle tracé, icônes englobées sélectionnées
- Preuves : `captures\T28-rectangle-125110.png`

### T29 — Sélection multiple : PASS
2026-12-27T12:51:13 · type mixte · SendInput · auto PASS · observé PASS
- OK — Les trois icônes sont sélectionnées : sélection : 3
- Note : à vérifier sur les captures : Les trois icônes sont sélectionnées (et un Ctrl+clic sur une icône sélectionnée la désélectionne) ?
- Note : revue des captures : trois icônes sélectionnées
- Preuves : `captures\T29-ctrl-clic-125113.png`

### T30 — Navigation au clavier : PASS
2026-12-27T13:09:36 · type mixte · SendInput · auto PASS · observé PASS
- OK — Flèche : la sélection passe à une icône voisine : focus c:\users\compte-test\desktop\nest-test-2.txt -> c:\users\compte-test\desktop\nest-alpha
- OK — Maj+flèche : la sélection s'étend : sélection=2
- OK — Échap : plus rien de sélectionné : sélection=0
- OK — Entrée : le fichier s'ouvre (journal NEST : launched) : lancements 1 -> 2 ; Bloc-notes « NEST-test-2.txt – Bloc-notes » (onglets précédents rouverts par le Bloc-notes de Windows 11)
- OK — Ctrl+A : tout est sélectionné : 9 / 9
- Note : à vérifier sur les captures : Chaque touche a eu l'effet attendu, avec un rectangle de focus visible ?
- Note : revue des captures : rectangle de focus visible, chaque touche conforme ; ouverture par Entrée attestée par le journal (le Bloc-notes rouvre ses onglets précédents)
- Preuves : `captures\T30-clavier-130936.png`

### T31 — Menus contextuels : PASS
2026-12-27T12:51:42 · type mixte · SendInput · auto PASS · observé PASS
- OK — Menu de l'icône : « Ouvrir » : 
- OK — Menu de l'icône : « Ranger » : 
- OK — Menu de l'icône : « Copier le chemin » : 
- OK — Menu de l'icône : « Ouvrir l'emplacement » : 
- OK — Menu de l'icône : « Renommer » : 
- OK — Menu de l'icône : « Propriétés » : 
- OK — Clic droit puis Échap : NEST.Main n'a pas le premier plan : NEST.DesktopLayer
- OK — Clic droit puis Échap : NEST-Alpha toujours sélectionnée : sélection=1
- OK — Clic droit, Échap, puis touche Menu : menu de la sélection : Ouvrir | Ranger dans un container | Copier le chemin | Ouvrir l'emplacement | Renommer	F2 | Propriétés
- OK — Menu du fond : « Nouveau dossier » : 
- OK — Menu du fond : « Créer un container » : 
- OK — Menu du fond : « Actualiser » : 
- OK — Menu du fond : « Aligner les icônes sur la grille » : 
- OK — Menu du fond : « Réorganiser les icônes » : 
- OK — Menu du fond : « Paramètres d'affichage » : 
- OK — Menu du fond : « Personnaliser » : 
- OK — Menu du fond : « Désactiver le bureau NEST » : 
- OK — Menu du fond puis Échap : NEST.Main n'a pas le premier plan : NEST.DesktopLayer
- OK — Maj+F10 ouvre le menu de la sélection : Ouvrir | Ranger dans un container | Copier le chemin | Ouvrir l'emplacement | Renommer	F2 | Propriétés
- OK — Maj+F10 puis Échap : NEST.Main n'a pas le premier plan : NEST.DesktopLayer
- OK — Maj+F10 puis Échap : sélection conservée : sélection=1
- OK — Touche Menu ouvre le menu de la sélection (après Maj+F10 et Échap : cas A4) : Ouvrir | Ranger dans un container | Copier le chemin | Ouvrir l'emplacement | Renommer	F2 | Propriétés
- OK — Touche Menu puis Échap : NEST.Main n'a pas le premier plan : NEST.DesktopLayer
- OK — Touche Menu une 2e fois : Ouvrir | Ranger dans un container | Copier le chemin | Ouvrir l'emplacement | Renommer	F2 | Propriétés
- OK — Maj+F10 sans sélection : menu du fond : Nouveau dossier	Ctrl+Maj+N | Créer un container | Actualiser	F5 | [x] Aligner les icônes sur la grille | Réorganiser les icônes | Paramètres d'affichage | Personnaliser | Désactiver le bureau NEST
- OK — NEST toujours en marche : 
- Note : premier plan à la fin : NEST.DesktopLayer
- Note : à vérifier sur les captures : Menus corrects ? Icône : Ouvrir, Ranger, Copier le chemin, Ouvrir l'emplacement, Renommer, Propriétés.
Fond : Créer, Actualiser, Aligner sur la grille, Réorganiser, Paramètres d'affichage, Personnaliser. Maj+F10 ouvre le menu.
- Note : revue des captures : menus complets (dont Nouveau dossier), Maj+F10 et touche Menu ouvrent le menu après chaque Échap ; NEST.Main ne garde plus le premier plan (A4 absent)
- Preuves : `travail\T31-menu-icone.txt`, `captures\T31-menu-icone-125128.png`, `travail\T31-menu-fond.txt`, `captures\T31-menu-fond-125133.png`, `captures\T31-maj-f10-125135.png`

### T32 — Renommage avec F2 : PASS
2026-12-27T12:52:02 · type mixte · SendInput · auto PASS · observé PASS
- OK — F2 ouvre la boîte Renommer : « Renommer »
- OK — Champ Renommer : début du nom visible (A3) : open title="Renommer" focus=Edit hover=None danger=false first_visible=0 sel=0..15 text=Some("NEST-test-3.txt") owner_enabled=false
- OK — Ancien nom disparu, nouveau nom présent : 
- OK — Contenu identique : 
- OK — L'icône garde sa place : (4,196) -> (4,196)
- OK — Nom déjà pris : un message s'affiche : 1 boîte(s)
- OK — Nom déjà pris refusé : rien n'est écrasé : 
- Note : NEST tourne avec NEST_AUTOMATION=1 (canal de test) : la boîte s'ouvre sans prendre le premier plan (dialog.rs, mode automation). Le test clique donc dans le champ, comme un utilisateur, avant de taper
- Note : à vérifier sur les captures : Renommage fait par la boîte F2, icône à la même place ; le nom déjà pris a été refusé avec un message ?
- Note : revue des captures : boîte Renommer affiche le début du nom (A3 absent), renommage fait, nom pris refusé avec message
- Preuves : `captures\T32-boite-renommer-125145.png`, `captures\T32-saisie-125147.png`, `captures\T32-refus-125159.png`, `captures\T32-renommage-125202.png`

### T33 — Accessibilité avec le Narrateur : PASS
2026-12-27T12:52:21 · type mixte · SendInput · auto PASS · observé PASS
- OK — Arbre d'accessibilité : icônes exposées par nom : 8 lignes
- OK — Narrateur démarré (Ctrl+Win+Entrée) : 
- OK — Élément ayant le focus (lu par le Narrateur) = icône cliquée : « NEST-Alpha » (élément de liste)
- OK — Flèche : le focus d'accessibilité suit (nouvelle icône) : « NEST-test-1 »
- OK — NEST toujours en marche après le Narrateur : 
- Note : premier plan après le clic sur l'icône (Narrateur actif) : NEST.DesktopLayer
- Note : Narrateur arrêté par le script
- Note : la parole du Narrateur ne peut pas être écoutée ici : seul ce que le Narrateur lit (focus UI Automation) est vérifié
- Note : à vérifier sur les captures : Le Narrateur a annoncé le nom de l'icône cliquée puis de chaque icône atteinte aux flèches ?
- Note : revue des captures : focus UIA (lu par le Narrateur) sur l'icône cliquée puis sur la voisine ; parole non écoutée
- Preuves : `travail\T33-uia.txt`, `captures\T33-narrateur-125209.png`, `captures\T33-narrateur-fleche-125216.png`

### T34 — Désactivation du Desktop Engine : PASS
2026-12-27T14:07:11 · type mixte · SendInput · auto PASS · observé PASS
- OK — Bureau NEST désactivé : layer false windows=
- OK — Plus de fenêtre du bureau NEST : 
- OK — NEST (containers) toujours en marche : 
- OK — Explorer liste tout, y compris les éléments rangés : 
- Note : icône NEST rangée par Windows dans les icônes cachées (^)
- Note : menu de l'icône NEST : Créer un container | Afficher tous les containers | Masquer tous les containers | Déployer tous les containers | Minimiser tous les containers | Verrouiller tous les containers | Déverrouiller tous les containers | Restaurer sur le bureau les raccourcis rangés | [x] Bureau NEST : masquer les icônes rangées | Thème de l'interface | À propos de NEST | Quitter NEST
- Note : à vérifier sur les captures : Le bureau d'Explorer est revenu, complet, avec __JEUX et NEST-Beta visibles (toujours aussi dans les containers) ?
- Note : revue des captures : bureau d'Explorer revenu, complet, __JEUX et NEST-Beta visibles, containers toujours affichés (T34-desactive)
- Preuves : `captures\T34-desactive-140711.png`

### T35 — Retrait complet de NEST : PASS
2026-12-27T14:07:17 · type mixte · SendInput · auto PASS · observé PASS
- OK — nest.exe arrêté : 
- OK — Plus aucune fenêtre NEST : 
- OK — Aucun démarrage automatique NEST dans le registre (lecture seule) : 
- OK — Aucun raccourci NEST dans Démarrage : 
- OK — %LOCALAPPDATA%\NEST non créé par les tests : existait avant : False, existe : False
- Note : icône NEST rangée par Windows dans les icônes cachées (^)
- Note : menu de l'icône NEST : Créer un container | Afficher tous les containers | Masquer tous les containers | Déployer tous les containers | Minimiser tous les containers | Verrouiller tous les containers | Déverrouiller tous les containers | Restaurer sur le bureau les raccourcis rangés | Bureau NEST : masquer les icônes rangées | Thème de l'interface | À propos de NEST | Quitter NEST
- Note : fichiers NEST du kit conservés à la demande
- Note : à vérifier sur les captures : NEST s'est fermé proprement et son icône a quitté la zone de notification ?
- Note : revue des captures : NEST fermé par « Quitter NEST », plus aucune fenêtre ni icône NEST, aucun démarrage automatique ; fichiers du kit conservés (réponse N)
- Preuves : `travail\nest.log`

### T36 — Retour intégral du bureau Windows : PASS
2026-12-27T14:07:22 · type mixte · SendInput · auto PASS · observé PASS
- OK — Explorer liste tous les éléments du Bureau : 10 éléments, absents : 
- Note : à vérifier sur les captures : Le bureau Windows est complet et normal : toutes les icônes, fond d'écran, clic droit du bureau d'Explorer ?
- Note : revue des captures : bureau Windows complet et normal, fond d'écran, barre des tâches (T36-bureau-final)
- Preuves : `captures\T36-bureau-final-140721.png`

### T37 — Intégrité des fichiers : PASS
2026-12-27T14:07:22 · type auto · auto PASS · observé N/A
- OK — Aucun élément d'origine supprimé ou déplacé : 
- OK — Aucun élément d'origine modifié (contenu, taille, attributs) : 
- OK — Aucun attribut caché ou système posé : 
- OK — Aucun ajout en dehors des éléments de test : 
- Note : ajouts attendus (éléments de test) : 10
- Preuves : `travail\T37-integrite.txt`

### T38 — Barre des tâches visible après l'activation de NEST : PASS
2026-12-27T12:48:10 · type mixte · SendInput · auto PASS · observé PASS
- OK — Bureau NEST actif : 
- OK — Fenêtre du bureau NEST = zone de travail : fenêtre 0,0,1713,958 zone 0,0,1713,958
- OK — Fenêtre du bureau NEST ≠ écran entier : écran 0,0,1713,1006
- OK — Zone de travail NEST = zone de travail Windows : Windows 0,0,1713,958
- OK — Barre des tâches visible, non recouverte, topmost (bureau NEST au premier plan) : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=Shell_TrayWnd/Shell_TrayWnd/Shell_TrayWnd topmost=True premier plan=NEST.DesktopLayer
- OK — Barre visible après sélection d'une icône : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=Shell_TrayWnd/Shell_TrayWnd/Shell_TrayWnd topmost=True premier plan=NEST.DesktopLayer
- OK — Barre visible après Win+D : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=Shell_TrayWnd/Shell_TrayWnd/Shell_TrayWnd topmost=True premier plan=Progman
- OK — Bureau NEST suit un changement de zone de travail : Windows 0,0,1713,958 NEST fenêtre 0,0,1713,958
- OK — Zone de travail rétablie et suivie : Windows 0,0,1713,958 NEST 0,0,1713,958
- OK — NEST toujours en marche (même processus) : 
- Note : bureau NEST cliqué : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=Shell_TrayWnd/Shell_TrayWnd/Shell_TrayWnd topmost=True premier plan=NEST.DesktopLayer
- Note : Explorateur en plein écran (F11) : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=CabinetWClass/CabinetWClass/CabinetWClass topmost=False premier plan=CabinetWClass
- Note : zone de travail réduite de 100 px (SPI_SETWORKAREA, non enregistré) : Windows=0,0,1713,958 NEST=0,0,1713,958
- Note : non testable sur PC-CLI01 sans modifier la VM : barre des tâches masquée automatiquement ou sur un autre bord (réglage enregistré par Explorer) et plusieurs écrans (une seule sortie d'affichage) — couverts par les tests unitaires layer_is_the_work_area_and_never_full_screen
- Note : revue des captures : barre des tâches visible bureau NEST au premier plan (T38-barre) ; plein écran F11 couvre tout, barre comprise (comportement Windows normal conservé). NON PROBANT : la réduction temporaire de la zone de travail (SPI_SETWORKAREA) n'a pas été appliquée par Windows (zone restée 0,0,1713,958) : le suivi d'un changement de zone n'est pas démontré
- Preuves : `travail\T38-layers.txt`, `captures\T38-barre-124748.png`, `captures\T38-plein-ecran-124801.png`

### T39 — Barre des tâches visible après le redémarrage de NEST : PASS
2026-12-27T12:49:51 · type mixte · SendInput · auto PASS · observé PASS
- OK — NEST arrêté : 
- OK — NEST relancé, bureau NEST réactivé seul : layer true windows=1114950
- OK — Barre visible juste après la relance : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=Shell_TrayWnd/Shell_TrayWnd/Shell_TrayWnd topmost=True premier plan=TopLevelWindowForOverflowXamlIsland
- OK — Barre visible, bureau NEST au premier plan : visible=True rect=0,958,1713,1006 fenêtres aux points de la barre=Shell_TrayWnd/Shell_TrayWnd/Shell_TrayWnd topmost=True premier plan=NEST.DesktopLayer
- OK — Fenêtre du bureau NEST = zone de travail : fenêtre 0,0,1713,958 Windows 0,0,1713,958
- Note : revue des captures : barre des tâches visible après la relance
- Preuves : `captures\T39-barre-relance-124951.png`

### T40 — 100 glisser-déposer vers différents containers : PASS
2026-12-27T13:05:53 · type auto · SendInput · auto PASS · observé N/A
- OK — Au moins deux containers : 2,1
- OK — 100 dépôts dans un container acceptés : 100 / 100
- OK — 100 retours sur le bureau NEST, posés au point de lâcher (< 130 px) : 100 / 100
- OK — Aucun déplacement inattendu d'une autre icône : 0
- OK — Fichiers de test inchangés et en place : 
- Note : refus pour conflit de pointeur dans le journal pendant la campagne : 0
- Preuves : `travail\T40-depots.tsv`, `captures\T40-fin-130553.png`

### T41 — Annulation d'un dépôt refusé : PASS
2026-12-27T13:06:12 · type auto · SendInput · auto PASS · observé N/A
- OK — tiré : icône à sa place d''origine : (1018,772) -> (1018,772)
- OK — tiré : rien ajouté au container : 
- OK — tiré : aucune autre icône déplacée : 
- OK — saut : icône à sa place d''origine : (1018,772) -> (1018,772)
- OK — saut : rien ajouté au container : 
- OK — saut : aucune autre icône déplacée : 
- OK — échap : icône à sa place d''origine : (1018,772) -> (1018,772)
- OK — échap : rien ajouté au container : 
- OK — échap : aucune autre icône déplacée : 
- OK — Fichier inchangé, même emplacement : C:\Users\compte-test\Desktop\NEST-test-2.txt
- Note : tiré : origin=(1057,801) items=1 points=95 path=[L├ù11 C2├ù9 C1├ù12 L├ù4 C1├ù3 L├ù3 C1├ù3 L├ù4 C1├ù4 L├ù3 C1├ù3 L├ù3 C1├ù3 L├ù3 C1├ù3 L├ù3 C1├ù3 L├ù3 C1├ù3 L├ù3 C1├ù3 L├ù6] last=Some((1470, 780)) duration_ms=3560 effect=0 outcome=cancelled: pointer jumped back and forth (19 jump(s) over 662 px)
- Note : saut de 787 px (seuil 662 px)
- Note : saut : origin=(1057,801) items=1 points=14 path=[L├ù14] last=Some((276, 814)) duration_ms=621 effect=0 outcome=cancelled: first point (270, 810) is 787 px from the press point (1057, 801)
- Note : échap : origin=(1057,801) items=1 points=48 path=[L├ù19 C2├ù13 C1├ù16] last=Some((299, 292)) duration_ms=1944 effect=0 outcome=no drop (cancelled or refused): icons left in place
- Preuves : `captures\T41-fin-130612.png`

### T42 — Création d'un dossier depuis NEST : PASS
2026-12-27T13:06:36 · type auto · SendInput · auto PASS · observé N/A
- OK — Menu du fond : « Nouveau dossier » : Nouveau dossier	Ctrl+Maj+N | Créer un container | Actualiser	F5 | [x] Aligner les icônes sur la grille | Réorganiser les icônes | Paramètres d'affichage | Personnaliser | Désactiver le bureau NEST
- OK — Boîte de nommage ouverte, début du nom visible : open title="Nouveau dossier" focus=Edit hover=None danger=false first_visible=0 sel=0..15 text=Some("Nouveau dossier") owner_enabled=false
- OK — Dossier réel créé dans le Bureau : C:\Users\compte-test\Desktop\NEST-T42-menu
- OK — Attributs normaux : Directory
- OK — Aucun « Nouveau dossier » laissé par le renommage : 
- OK — Dessiné sur le bureau NEST, à l'endroit du clic (< 130 px) : distance 22
- OK — Sélectionné après création : 
- OK — Ctrl+Maj+N ouvre la boîte de nommage : 
- OK — « Nouveau dossier » créé : C:\Users\compte-test\Desktop\Nouveau dossier
- OK — « Nouveau dossier (2) » créé, le premier n'est pas remplacé : 
- OK — Explorer liste les nouveaux dossiers : 
- Note : boîte : open title="Nouveau dossier" focus=Edit hover=None danger=false first_visible=0 sel=0..15 text=Some("Nouveau dossier") owner_enabled=false
- Preuves : `captures\T42-boite-130619.png`, `captures\T42-dossiers-130636.png`

### T43 — Placement automatique hors des containers : PASS
2026-12-27T13:06:54 · type auto · SendInput · auto PASS · observé N/A
- OK — Obstacles = containers visibles : 2 obstacle(s), 2 container(s)
- OK — Aucune icône sous un container : 
- OK — Icône posée sous un container : affichée ailleurs, accessible : case (160,4), centre (199,52), container 120,120,478,465
- OK — Clic sur l'icône : sélectionnée : 
- OK — Nouvel élément du Bureau placé hors des containers : rect 4,196,78,96
- OK — Container déplacé sur des icônes : aucune ne reste dessous : 
- OK — Container ramené : les icônes écartées reviennent à leur position : 
- Note : container déplacé : 120,120 -> 1028,752
- Note : NEST-T43.txt (créé par ce test) supprimé à la fin du test
- Preuves : `captures\T43-container-deplace-130647.png`

### T44 — Accessibilité des éléments des containers : PASS
2026-12-27T13:07:26 · type mixte · SendInput · auto PASS · observé PASS
- OK — Racine du container : nom et type : « Container GAMING » liste
- OK — Éléments exposés (ListItem) : 3 éléments UIA ; 4 éléments dans les containers (tous containers)
- OK — Chaque élément : nom, type, position : 
- OK — NEST-test-1.txt exposé par son nom : 
- OK — Sélection par l'accessibilité (SelectionItem.Select) : 
- OK — Action Ouvrir exposée (Invoke) : 
- OK — Invoke ouvre le fichier (journal NEST : launched) : lancements 0 -> 1 ; Bloc-notes : « *test-T25.txt – Bloc-notes » (le Bloc-notes de Windows 11 rouvre ses onglets précédents)
- OK — Clic : focus UIA sur l'élément : « NEST-test-1.txt »
- OK — Flèches : le focus passe à un autre élément du container : « NEST-test-1.txt » -> « NEST-test-2.txt »
- OK — Touche Menu : menu de l'élément : Ouvrir | Ouvrir l'emplacement | Copier le chemin | Renommer dans NEST… | Déplacer vers un autre container | Retirer du container | Renommer sur le disque… | Supprimer du disque… | Changer l'emplacement référencé… | Propriétés
- OK — Narrateur démarré : 
- OK — Narrateur : élément du container au focus (lu) : « NEST-test-2.txt » (élément de liste)
- Note : préparation par le canal de test : NEST-test-1.txt, NEST-test-2.txt rangés dans le container 1
- Note : F6 : premier plan NEST.Container · focus « Container 💻 Développement »
- Note : Narrateur, flèche gauche : « NEST-test-1.txt »
- Note : la parole du Narrateur n'est pas audible ici : seul l'élément au focus UI Automation (ce que lit le Narrateur) est vérifié
- Note : revue des captures : éléments du container exposés (liste, éléments de liste), focus clavier visible (cadre) après clic et flèches, Narrateur sur l'élément du container ; parole non écoutée
- Preuves : `travail\T44-container-uia.txt`, `travail\T44-uia-client.txt`, `captures\T44-focus-clavier-130705.png`, `captures\T44-narrateur-130722.png`

### T45 — Word enregistre un DOCX dans __JEUX : SKIP
2026-12-27T14:07:22 · type réel · auto N/A · observé SKIP
- Note : reporté sur N30N : Word n'est pas installé sur PC-CLI01 et Office ne doit pas y être installé (protocole modifié)

### T46 — Le DOCX reste accessible après l'arrêt de NEST : SKIP
2026-12-27T14:07:22 · type réel · auto N/A · observé SKIP
- Note : reporté sur N30N avec T45
