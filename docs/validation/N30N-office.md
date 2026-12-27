# N30N — T45 / T46 : Word et Excel enregistrent dans un dossier rangé par NEST

Date : 27/12/2026, 14:32–14:34. Build : commit `18435bd`, `nest.exe` sha256
`1D30900B8A4F1FBB1566EA9A9D1927DDA94E3B89EEA9964B5AFA53222C019938` (le même exécutable
que sur PC-CLI01).

## Environnement

| | N30N (poste de développement) |
|---|---|
| Système | Windows 11 26300, français |
| Shell | **shell tiers** (pas Explorer.exe) ; le Bureau est le dossier `Desktop` du profil |
| Office | Microsoft 365 (Word et Excel 16) ; Excel s'affiche « Produit sans licence », mais il a enregistré normalement |
| NEST de l'utilisateur | laissé en marche, sans y toucher (même processus avant et après) ; données inchangées (dernière écriture avant le test) |
| NEST de test | copie de l'exécutable, données isolées (`NEST_DATA_DIR` temporaire), canal de test `NEST_AUTOMATION=1` (verrou d'instance distinct) |

Fichiers utilisés : uniquement ceux créés par le test, à savoir le dossier `NEST-TEST-WORD` sur le
Bureau, `NEST-TEST-Word.docx` et `NEST-TEST-Excel.xlsx`. Aucun document personnel n'a été
ouvert ni modifié, aucune écriture n'a eu lieu dans le registre, et aucune application
n'était déjà ouverte : le script refuse de démarrer si Word ou Excel tourne.

## Méthode

* **Office** : Word et Excel sont lancés par COM, avec une fenêtre visible. Un document est
  créé, puis la boîte native « Enregistrer sous » est ouverte (`Dialogs(84)` pour Word et
  `Dialogs(5)` pour Excel), comme le fait F12.
* **Boîte « Enregistrer sous »** : elle est pilotée sans souris ni clavier, donc sans gêner
  le poste.
  * MSAA (`accSelect`) sélectionne « Bureau » dans le volet de navigation.
  * UI Automation trouve `NEST-TEST-WORD` dans la liste. La liste est virtualisée, d'où le
    passage par `ItemContainerPattern`.
  * `NEST-TEST-WORD` est ouvert par `Invoke`, c'est-à-dire le double-clic.
  * Le nom est écrit par `WM_SETTEXT` et le bouton Enregistrer est actionné par `BM_CLICK`.
  * **Aucun chemin n'est saisi.** UI Automation n'expose pas les contrôles Win32 de cette
    boîte quand elle appartient à Office, d'où le recours à MSAA.
* **Réouverture** : le fichier est rouvert en lecture seule par COM (`Documents.Open` ou
  `Workbooks.Open`) dans une nouvelle instance, et son contenu est comparé au texte écrit.
* **NEST** : le dépôt dans le container passe par la vraie cible de dépôt OLE (`nestctl drop`,
  objet de données du shell). La disparition de l'icône libre est lue par `layer-items`
  dans le bureau NEST de l'instance de test.

## Résultats

T45 Word : PASS. T45 Excel : PASS. T46 Word et Excel : PASS. 0 échec.

| Étape | Word | Excel |
|---|---|---|
| `NEST-TEST-WORD`, vrai dossier, dessiné sur le bureau NEST, puis rangé dans le container de test ; icône libre disparue ; dossier toujours au même endroit sur le disque | OK | (même dossier) |
| Boîte native « Enregistrer sous » ouverte (sur « Documents ») | OK | OK |
| Volet de navigation › Bureau → « Adresse : Bureau » | OK | OK |
| `NEST-TEST-WORD` visible dans la liste du Bureau alors qu'il est rangé dans un container | OK | OK |
| Ouverture du dossier → « Adresse : …\Desktop\NEST-TEST-WORD » | OK | OK |
| Nom saisi, Enregistrer, application fermée | OK | OK |
| Fichier dans `NEST-TEST-WORD` | 13 496 octets | 8 565 octets |
| Réouverture, contenu intact | OK | OK |
| **T46** : instance NEST de test arrêtée, fichier rouvert, contenu intact | OK | OK |

Empreintes SHA-256 des fichiers produits :

* `NEST-TEST-Word.docx` : `2A9E5DC434EA90F5C24F3F69C21A00ABD6C86C611866AC3340EC9FF477E8D7AA`
* `NEST-TEST-Excel.xlsx` : `B8795C61585F6E69A0E4F46843D1EEF99E01D74311918B2FAEE76FACB4FF3D9B`

Le journal de l'instance de test confirme le dépôt (`item added to container 2:
"…\Desktop\NEST-TEST-WORD" (Folder)`). Il confirme aussi que la fenêtre du bureau NEST a été
calée sur la zone de travail (1920 × 1148 sur un écran de 1920 × 1200, la barre des tâches
restant visible) et qu'elle a été retirée à l'arrêt (`desktop layer off`).

## Essais précédents (défauts du script, pas de NEST)

1. Les éléments du volet de navigation ont été cherchés par UI Automation, qui ne les
   expose pas dans les boîtes d'Office : la boîte est restée sur « Documents » et rien n'a
   été enregistré. Les boîtes ont été annulées et les documents fermés sans enregistrer.
2. Avec la navigation par MSAA, l'enregistrement s'est fait dans `NEST-TEST-WORD`, mais
   sous le nom proposé par l'application : le nom avait été écrit dans un autre champ.
3. Les fichiers portaient le bon nom, mais la relecture du champ a été faite par
   `GetWindowText`, qui ne lit pas un champ d'un autre processus. Corrigé par `WM_GETTEXT`.
4. Excel a été sauté : une instance sans fenêtre de l'essai précédent était encore en vie.
   Le script attend maintenant la fin de ses propres instances et arrête celles qui
   restent.

Les fichiers de ces essais ont été mis de côté, hors du Bureau, avant chaque nouvel essai.

## Limites

* **Shell** : N30N n'utilise pas Explorer.exe. La boîte « Enregistrer sous » est celle de
  Windows (shell32), indépendante du shell, mais l'affichage des icônes du Bureau par
  Explorer n'est pas couvert ici. Il l'est sur PC-CLI01 (T20–T26, T36).
* **Interactions** : elles ne passent ni par une souris ni par un clavier physiques. Elles
  utilisent MSAA, UI Automation et les messages de la boîte, qui sont les chemins utilisés
  par les outils d'accessibilité.
* **Réouverture** : elle se fait par COM (le fichier), pas par la boîte « Ouvrir ».
  L'aller-retour par la boîte « Ouvrir » est couvert sur PC-CLI01 avec le Bloc-notes (T25).
* **Licence** : Excel s'affichait « Produit sans licence ». L'enregistrement n'en a pas été
  empêché.
* **Bureau NEST de test** : il a été affiché environ une minute au-dessus du Bureau du
  poste. Il n'a pas été examiné à l'œil : seuls l'état lu par le canal de test et le
  journal ont été vérifiés.

## Rapport brut du script

```
14:32:34 [OK   ] NEST-TEST-WORD créé sur le Bureau (dossier réel)  …\Desktop\NEST-TEST-WORD (existait avant : True)
14:32:37 [OK   ] Instance NEST de test démarrée (canal de test)
14:32:40 [OK   ] Bureau NEST de test : NEST-TEST-WORD dessiné (icône libre)
14:32:42 [OK   ] NEST-TEST-WORD rangé dans le container de test (dépôt OLE par le canal de test)  container 2
14:32:42 [OK   ] Son icône libre a disparu du bureau NEST
14:32:42 [OK   ] Le dossier est toujours sur le disque, au même endroit  …\Desktop\NEST-TEST-WORD
14:32:42 ==== Word : création du document, boîte Enregistrer sous
14:32:47 [OK   ] Word : boîte Enregistrer sous native ouverte  « Enregistrer sous »
14:32:49 Word : adresse à l'ouverture « Adresse : Documents »
14:32:49 Word : volet de navigation › Bureau : ok select « Bureau »
14:32:49 [OK   ] Word : boîte sur le Bureau  Adresse : Bureau
14:32:50 [OK   ] Word : NEST-TEST-WORD visible depuis Bureau (rangé dans un container NEST)  ControlType.ListItem
14:32:50 Word : ouverture de NEST-TEST-WORD (Invoke) -> « Adresse : …\Desktop\NEST-TEST-WORD »
14:32:50 [OK   ] Word : dans NEST-TEST-WORD sans saisir de chemin  Adresse : …\Desktop\NEST-TEST-WORD
14:32:50 [OK   ] Word : nom du fichier dans la boîte  « NEST-TEST-Word »
14:32:50 [OK   ] Word : bouton Enregistrer
14:32:53 [OK   ] Word : enregistré, application fermée  …\Desktop\NEST-TEST-WORD\NEST-TEST-Word.docx
14:32:53 [OK   ] Word : NEST-TEST-Word.docx dans NEST-TEST-WORD, non vide  13496 octets
14:32:53 ==== Word : réouverture
14:33:11 processus WINWORD lancé par le test, toujours présent après Quit : arrêté
14:33:12 [OK   ] Word : rouvert, contenu intact  « Document de test NEST (T45) — Word. »
14:33:12 ==== Excel : création du document, boîte Enregistrer sous
14:33:15 [OK   ] Excel : boîte Enregistrer sous native ouverte  « Enregistrer sous »
14:33:17 Excel : adresse à l'ouverture « Adresse : Documents »
14:33:17 Excel : volet de navigation › Bureau : ok select « Bureau »
14:33:17 [OK   ] Excel : boîte sur le Bureau  Adresse : Bureau
14:33:17 [OK   ] Excel : NEST-TEST-WORD visible depuis Bureau (rangé dans un container NEST)  ControlType.ListItem
14:33:18 Excel : ouverture de NEST-TEST-WORD (Invoke) -> « Adresse : …\Desktop\NEST-TEST-WORD »
14:33:18 [OK   ] Excel : dans NEST-TEST-WORD sans saisir de chemin  Adresse : …\Desktop\NEST-TEST-WORD
14:33:18 [OK   ] Excel : nom du fichier dans la boîte  « NEST-TEST-Excel »
14:33:18 [OK   ] Excel : bouton Enregistrer
14:33:21 [OK   ] Excel : enregistré, application fermée  …\Desktop\NEST-TEST-WORD\NEST-TEST-Excel.xlsx
14:33:21 [OK   ] Excel : NEST-TEST-Excel.xlsx dans NEST-TEST-WORD, non vide  8565 octets
14:33:21 ==== Excel : réouverture
14:33:38 processus EXCEL lancé par le test, toujours présent après Quit : arrêté (×2)
14:33:39 [OK   ] Excel : rouvert, contenu intact  « Classeur de test NEST (T45) — Excel. »
14:33:39 [OK   ] Instance NEST de test arrêtée
14:33:39 [OK   ] NEST de l'utilisateur toujours en marche, même processus
14:33:47 [OK   ] T46 Word : accessible après l'arrêt de NEST (rouvert, contenu intact)  « Document de test NEST (T45) — Word. »
14:34:05 processus EXCEL lancé par le test, toujours présent après Quit : arrêté
14:34:06 [OK   ] T46 Excel : accessible après l'arrêt de NEST (rouvert, contenu intact)  « Classeur de test NEST (T45) — Excel. »
14:34:06 [OK   ] NEST-TEST-WORD toujours directement dans le Bureau  …\Desktop\NEST-TEST-WORD
14:34:06 Fin : 0 échec(s)
```

Les processus « toujours présents après Quit » étaient des instances Office sans fenêtre
lancées par le test lui-même. Le script les arrête pour qu'aucune ne reste en arrière-plan.
