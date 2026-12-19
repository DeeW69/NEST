# Procédure de test manuel — bureau NEST (D17)

Ce qui ne peut pas être vérifié automatiquement : vraie souris, vrai clavier, vrai
Explorer, plusieurs écrans, lecteur d'écran. Les tests automatiques déjà réussis
sont dans [VALIDATION-DESKTOP-ENGINE.md](VALIDATION-DESKTOP-ENGINE.md).

Cocher une case seulement après avoir **vu** le résultat attendu. Noter tout écart
avec la date, la version de Windows, le shell et le nombre d'écrans.

## Préparation (à faire une fois)

1. **Utiliser une machine de test** : machine virtuelle Windows 10 ou 11 (par
   exemple VMware Workstation), ou un compte Windows de test. Ne pas faire les
   tests A et B sur la session de travail : ils redémarrent Explorer et mettent
   en veille.
2. Copier `nest.exe` (build Release) dans un dossier de la machine de test.
3. Créer sur le bureau de test : 2 dossiers (`Alpha`, `Beta`), 3 fichiers texte,
   un raccourci, un document Word.
4. Lancer `nest.exe`. Clic droit sur l'icône de notification › cocher « Bureau
   NEST : masquer les icônes rangées ».
5. Ranger `Beta` dans un container (glisser depuis le bureau NEST, ou clic droit ›
   Ranger dans un container).

Attendu avant de commencer : le fond d'écran est identique à celui de Windows ;
`Beta` n'est plus dessiné sur le bureau, il est dans le container ; les autres
icônes sont là.

Pour revenir en arrière à tout moment : décocher l'option, ou quitter NEST. Le
bureau Windows réapparaît, complet ; rien n'est à restaurer.

## A. Windows standard (Explorer.exe)

- [ ] A1 Ordre des fenêtres : ouvrir le Bloc-notes, puis cliquer sur le bureau
      NEST. Le Bloc-notes reste au-dessus du bureau ; les containers sont
      au-dessus du bureau NEST, sous les applications.
- [ ] A2 Win+D : toutes les fenêtres disparaissent ; le bureau NEST et les
      containers restent visibles et utilisables. Win+D de nouveau : les
      fenêtres reviennent.
- [ ] A3 Alt+Tab : le bureau NEST et les containers n'apparaissent pas dans la
      liste, même après avoir cliqué sur le bureau NEST.
- [ ] A4 Application plein écran (vidéo en plein écran, jeu) : le bureau NEST ne
      passe jamais devant ; en quittant le plein écran, tout est en place.
- [ ] A5 Redémarrage d'Explorer (Gestionnaire des tâches › Explorateur Windows ›
      Redémarrer) : après quelques secondes, le bureau NEST est toujours là, sous
      les containers, au-dessus du bureau d'Explorer. La barre des tâches et
      l'icône de notification NEST reviennent.
- [ ] A6 Verrouillage (Win+L) puis déverrouillage : bureau NEST et containers
      intacts.
- [ ] A7 Veille puis réveil : bureau NEST intact ; fond d'écran correct.
- [ ] A8 Arrêt brutal : Gestionnaire des tâches › `nest.exe` › Fin de tâche. Le
      bureau d'Explorer réapparaît aussitôt avec **toutes** ses icônes, `Beta`
      compris. Relancer NEST : le bureau NEST revient (préférence conservée).
- [ ] A9 Boîtes Ouvrir / Enregistrer sous (Bloc-notes, Word) : le dossier Bureau
      montre tous les éléments, `Beta` compris ; enregistrer un fichier sur le
      Bureau : il apparaît sur le bureau NEST en moins d'une seconde.
- [ ] A10 Explorateur de fichiers › Bureau : mêmes éléments, aucun caché,
      aucun déplacé.

## B. WinRust

- [ ] B1 Mêmes tests que A1, A3, A4, A6, A7, A8 avec `rs-shell` +
      `rust-explorer --desktop`.
- [ ] B2 Win+D / « Afficher le bureau » de WinRust : le bureau NEST et les
      containers restent visibles.
- [ ] B3 Fermer puis relancer `rust-explorer --desktop` : le bureau NEST reste
      ancré au-dessus du nouveau bureau WinRust.
- [ ] B4 Rust Explorer › Bureau : tous les éléments visibles, `Beta` compris.

## C. Word et Excel

- [ ] C1 Word › Enregistrer sous › Bureau : enregistrer `test.docx`. Le fichier
      apparaît sur le bureau NEST, à la première place libre.
- [ ] C2 Excel › Ouvrir › Bureau : `Beta` est visible et s'ouvre.
- [ ] C3 Glisser l'icône du document Word du bureau NEST vers une fenêtre Word
      ouverte : Word l'ouvre (ou l'insère, selon Word). Le fichier reste sur le
      bureau.
- [ ] C4 Glisser un fichier depuis Word (pièce jointe, ou depuis l'explorateur)
      sur le bureau NEST : le fichier est copié dans le dossier Bureau et son
      icône apparaît là où il a été déposé.

## D. Glisser-déposer

- [ ] D1 Glisser une icône sur un autre point du bureau NEST : elle s'y déplace
      (grille activée : sur la cellule la plus proche). Aucun fichier n'est
      déplacé (vérifier dans l'explorateur).
- [ ] D2 Sélectionner 3 icônes (lasso), les glisser ensemble : elles gardent
      leur disposition relative.
- [ ] D3 Glisser une icône sur une autre (grille activée) : elle prend la
      cellule libre la plus proche, rien n'est superposé.
- [ ] D4 Menu du fond › décocher « Aligner les icônes sur la grille », déplacer
      une icône entre deux cellules : elle reste au pixel près. Recocher : elle
      s'aligne.
- [ ] D5 Quitter NEST, le relancer : toutes les positions sont conservées.
- [ ] D6 Glisser une icône sur un container : elle y est ajoutée et disparaît du
      bureau NEST. Le fichier n'a pas bougé.
- [ ] D7 Glisser un élément du container vers un point vide du bureau NEST : il
      quitte le container et réapparaît à cet endroit. Le fichier n'a pas bougé.
- [ ] D8 Glisser une icône vers un dossier ouvert dans l'explorateur : le shell
      décide (déplacement sur le même disque, comme d'habitude) ; l'icône
      disparaît du bureau NEST si le fichier a été déplacé.
- [ ] D9 Glisser la Corbeille sur un container : référence ajoutée ; rien n'est
      vidé ni supprimé.
- [ ] D10 Menu du fond › « Réorganiser les icônes » : retour en colonnes.

## E. Clavier

Cliquer d'abord sur une icône du bureau NEST (il reçoit alors le clavier).

- [ ] E1 Flèches : la sélection passe à l'icône voisine dans la direction.
- [ ] E2 Maj+flèches : la sélection s'étend. Ctrl+flèches puis Ctrl+Espace :
      sélection d'icônes non voisines.
- [ ] E3 Ctrl+A : tout est sélectionné. Échap : plus rien.
- [ ] E4 Entrée : la sélection s'ouvre (au-delà de 15 éléments, une confirmation
      est demandée).
- [ ] E5 F2 sur un fichier : boîte « Renommer » ; un nouveau nom renomme le
      fichier sur le disque, l'icône garde sa place. Un nom déjà utilisé est
      refusé avec un message, rien n'est écrasé.
- [ ] E6 Maj+F10 et touche Menu : menu de la sélection (ou du fond sans
      sélection).
- [ ] E7 Suppr : **rien ne se passe** (voulu). Alt+F4 sur le bureau NEST : rien
      ne se ferme.
- [ ] E8 F5 : actualisation.

## F. Narrateur

Démarrer le Narrateur (Ctrl+Win+Entrée).

- [ ] F1 Cliquer sur une icône : le Narrateur annonce son nom.
- [ ] F2 Flèches : chaque changement de focus est annoncé.
- [ ] F3 Mode balayage (Verr.Maj+Espace) : les icônes du bureau NEST sont listées
      comme éléments de liste ; « Activer » ouvre l'élément.
- [ ] F4 Arrêter le Narrateur : aucun effet sur NEST.

## G. Plusieurs écrans

Avec deux écrans de résolution ou de mise à l'échelle différentes, l'un à gauche
du principal (coordonnées négatives).

- [ ] G1 Le fond d'écran de chaque écran est le bon (y compris un fond
      différent par écran, et le mode « Étendre »).
- [ ] G2 Déplacer une icône sur l'écran secondaire : elle y reste après
      redémarrage de NEST, à la même place, à la bonne taille pour cet écran.
- [ ] G3 Changer la mise à l'échelle de l'écran secondaire (125 % → 150 %) : les
      icônes y restent, à la même place relative, à la nouvelle taille.
- [ ] G4 Débrancher l'écran secondaire : ses icônes apparaissent sur l'écran
      principal, toutes accessibles. Le rebrancher : elles retournent à leur
      place d'origine.
- [ ] G5 Changer l'écran principal (Paramètres › Affichage) : les icônes placées
      gardent leur écran ; les nouvelles vont sur le nouvel écran principal.
- [ ] G6 Lasso et glisser d'un écran à l'autre.

## H. Fond d'écran

- [ ] H1 Changer le fond d'écran (Paramètres › Personnalisation) : le bureau NEST
      suit en moins d'une seconde.
- [ ] H2 Diaporama toutes les minutes : le bureau NEST change d'image au plus
      tard au prochain changement de fenêtre active.
- [ ] H3 Couleur unie, puis mode « Mosaïque » : rendu identique à Windows.

## Fin des tests

- [ ] Décocher « Bureau NEST » : le bureau du shell réapparaît, complet.
- [ ] Vérifier dans l'explorateur : aucun fichier déplacé, renommé (hors E5),
      supprimé ou caché ; aucun attribut modifié.
