# Glisser-déposer dans NEST

## Principes

- NEST enregistre des **références** : un dépôt n'écrit, ne copie, ne déplace et ne
  supprime aucun fichier. L'effet renvoyé à la source est `DROPEFFECT_LINK`, ou
  `DROPEFFECT_COPY` si la source n'autorise pas LINK, **jamais `DROPEFFECT_MOVE`**.
  Une source qui n'autorise que MOVE est refusée (curseur « interdit »), et ce refus
  est journalisé. C'est couvert par un test unitaire (`drop_effect_is_never_move`).
- Un élément déjà présent dans le container n'est pas ajouté une seconde fois.

## Sources externes (OLE)

Chaque fenêtre container est une cible `IDropTarget` (`RegisterDragDrop`, OLE
initialisé en STA sur le thread UI). Les données sont lues dans cet ordre :

1. `SHCreateShellItemArrayFromDataObject`, qui comprend le format « Shell IDList
   Array » (PIDL). Pour chaque élément :
   - un chemin `SIGDN_FILESYSPATH` s'il existe ;
   - sinon le nom d'analyse `SIGDN_DESKTOPABSOLUTEPARSING` (par exemple
     `::{20D04FE0-…}` pour « Ce PC ») et le nom d'affichage du Shell.
2. `CF_HDROP` (`DragQueryFileW`), en secours.

Au premier `DragEnter` de chaque glisser, tous les formats offerts sont écrits dans
`nest.log` avec leur `tymed`, ainsi que les effets autorisés.

### rs-desktop (rust-explorer)

Analyse **statique** des binaires installés (`C:\Program Files\rust-explorer\`), faite
en lecture seule. La fenêtre `Progman` titrée « rs-desktop » appartient à
`rust-explorer.exe`.

- Ses imports de glisser-déposer sont `SHDoDragDrop`, `RegisterDragDrop`,
  `OleInitialize` et `DragQueryFileW`. Il manipule aussi des PIDL avec
  `SHParseDisplayName`, `ILCombine` et `ILGetSize`.
- Il référence les formats enregistrés « Shell IDList Array », « Preferred
  DropEffect », « FileGroupDescriptorW » et « FileGroupDescriptor ».
- On n'y trouve pas `SHCreateDataObject`.

Conclusion : rs-desktop construit probablement son propre objet de données à partir
de PIDL. La présence de `CF_HDROP` n'y est **pas garantie**, d'où la lecture de
l'IDList en premier.

Le cas « IDList seul » est vérifié automatiquement : un objet de données du Shell
pour « Ce PC » n'offre que `Shell IDList Array` et `Preferred DropEffect`, et
l'élément est bien ajouté.

**À confirmer par un glisser réel depuis rs-desktop** : les formats réellement
offerts apparaîtront dans le journal (« drag enter on container … formats […] »).

### Formats observés (objets de données du Shell, test automatisé)

| Élément                 | Formats offerts                                                                                                  |
|-------------------------|------------------------------------------------------------------------------------------------------------------|
| Fichier `.exe`          | Shell IDList Array, CF_HDROP, FileName, FileContents, FileNameW, FileGroupDescriptorW, ZoneIdentifier             |
| Dossier + `.lnk`        | Shell IDList Array, CF_HDROP, FileName, FileNameW, ZoneIdentifier                                                |
| « Ce PC » (virtuel)     | Shell IDList Array, Preferred DropEffect                                                                         |

## Retour visuel

- Le container survolé reçoit un contour d'accent. La cellule de destination est mise
  en évidence quand le pointeur est sur une case. Un dépôt refusé s'affiche en rouge.
- Un container minimisé survolé plus de 700 ms se déploie temporairement, puis se
  replie quand le glisser le quitte ou se termine.

## Glisser interne (entre cases et containers)

- Appui sur un élément, puis déplacement au-delà du seuil système (`SM_CXDRAG` /
  `SM_CYDRAG`).
- L'élément suit le pointeur (capture souris). Si l'élément appartient à la sélection
  (Ctrl+clic), toute la sélection suit, dans l'ordre des cases.
- Dans un même container, un seul élément est déplacé ou échangé avec la case visée.
- Vers un autre container, les éléments sont insérés à la case visée, en décalant
  jusqu'au premier trou, ou ajoutés à la fin.
- Les cases vides sont conservées. Relâcher hors d'un container annule sans rien
  changer.

## Ajout manuel

Menu contextuel du container : « Ajouter des fichiers ou applications… » ou « Ajouter
un dossier… ».

- Boîte de dialogue `IFileOpenDialog` avec multi-sélection.
- Les raccourcis ne sont pas résolus (`FOS_NODEREFERENCELINKS`) : c'est le `.lnk`
  lui-même qui est ajouté.

## Tests

- **Automatisés** : la commande `drop` exécute le vrai code de la cible sur un objet
  de données du Shell (`BHID_DataObject`). La commande `drag` passe par le même code
  que la souris (début, survol, dépôt). Les commandes `ole-over` / `ole-leave`
  couvrent le retour visuel et le déploiement temporaire. Aucune simulation de souris
  ou de clavier n'est utilisée.
- **En attente de test manuel** :
  - glisser réel depuis le bureau rs-desktop, depuis l'Explorateur et entre deux
    containers à la souris ;
  - curseurs ;
  - boîte de dialogue d'ajout.
