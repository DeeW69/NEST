# Persistance et mode Organisation

## Fichiers (`%LOCALAPPDATA%\NEST\`)

| Fichier                              | Rôle                                                                    |
|--------------------------------------|-------------------------------------------------------------------------|
| `containers.json`                    | Configuration : schéma versionné (`version`), containers du premier au dernier plan |
| `containers.json.bak`                | Version lisible précédente, mise à jour avant chaque remplacement       |
| `backups\containers-<horodatage>.json` | Une copie par session, au démarrage ; les 5 plus récentes sont gardées |
| `containers.corrupt-<horodatage>.json` | Fichier illisible mis de côté, jamais écrasé                          |
| `shortcuts\`                         | Raccourcis rangés en mode Organisation                                  |
| `organize-journal.log`               | Journal des déplacements de raccourcis (une ligne JSON par étape)       |
| `desktop-filter.txt`                 | Éléments du bureau affichés dans un container, pour le programme qui dessine le bureau (D16) |
| `logs\nest.log`                      | Journal de l'application                                                |

## Ce qui est enregistré

Pour chaque container :

- titre et emoji ;
- position, taille et hauteur déployée ;
- états minimisé et verrouillé ;
- ordre de superposition, donné par l'ordre des containers dans le fichier ;
- GRID : colonnes, lignes, Auto Resize / Fixed Size, taille d'icônes, espacements,
  marges, affichage des noms ;
- apparence : couleurs, opacité, bordure, rayon, ombre, affichage du titre ;
- éléments : cible (chemin physique), type, nom, nom personnalisé, état Organisation
  et identité du fichier (`file_ref` : numéro de série du volume et identifiant de
  fichier NTFS / ReFS, pour retrouver un original renommé ou déplacé) ;
- cases, cases vides comprises.

Un container déployé temporairement par un glisser est enregistré minimisé.

Extrait :

```json
{
  "version": 1,
  "app": "NEST 0.2.0",
  "containers": [
    {
      "id": 1,
      "title": "🎮 Gaming",
      "rect": { "x": 150, "y": 150, "width": 448, "height": 432 },
      "minimized": false,
      "locked": false,
      "grid": { "columns": 4, "rows": 3, "auto_resize": true, "icon_size": 48, "...": "..." },
      "style": { "background": "#1E1F22", "background_opacity": 85, "...": "..." },
      "slots": [1, null, 2],
      "items": [{ "id": 1, "target": "C:\\Games\\Steam\\steam.exe", "kind": "application", "name": "steam" }]
    }
  ]
}
```

### Compatibilité des anciennes configurations

`file_ref` est facultatif : un fichier écrit par une version précédente se charge tel
quel (même `version` de schéma). L'identité est ajoutée au démarrage pour chaque
original présent ; rien d'autre ne change et aucun fichier n'est déplacé. L'état
« introuvable » n'est jamais enregistré : il est recalculé à chaque vérification.
## Fiabilité

- **Écriture atomique** :
  1. le contenu est écrit dans `containers.json.tmp`, puis forcé sur le disque ;
  2. la version précédente, si elle est lisible, est copiée en `.bak` ;
  3. le fichier temporaire remplace le principal par un renommage.
- **Sauvegarde différée** : plusieurs modifications rapprochées donnent une seule
  écriture, 800 ms après la dernière. L'enregistrement est aussi fait immédiatement
  à la fermeture, à la fin de session Windows (`WM_ENDSESSION`), et après toute
  opération du mode Organisation.
- **Corruption** : un fichier illisible est déplacé vers `containers.corrupt-…`. NEST
  charge alors la sauvegarde lisible la plus récente : d'abord `.bak`, puis
  `backups\`. L'utilisateur est prévenu, et un fichier sain est écrit aussitôt. Une
  valeur invalide, par exemple une grille 9 × 3, rend le fichier illisible plutôt que
  d'être corrigée en silence.
- **Compatibilité** : chaque champ a une valeur par défaut, donc un fichier plus
  ancien ou incomplet se charge.

## Mode Organisation (raccourcis du bureau)

Le mode **Référence** reste le mode par défaut : NEST ne touche à aucun fichier.

> **Depuis D16, ce mode n'est plus proposé** : l'appartenance à un container ne doit
> jamais déplacer un fichier. Les raccourcis déjà rangés restent restaurables comme
> décrit ci-dessous.

Le mode **Organisation** était proposé par élément (« Ranger dans NEST (retirer du
bureau)… »), uniquement si toutes ces conditions sont réunies :

- l'élément est un raccourci `.lnk` ou `.url` ;
- il se trouve directement dans le dossier Bureau de l'utilisateur ;
- la dernière sauvegarde de la configuration a réussi.

L'opération se déroule ainsi :

1. Une confirmation explicite décrit exactement ce qui va se passer.
2. Le journal reçoit une ligne `begin`.
3. Le fichier raccourci est déplacé, jamais copié ni supprimé, vers `shortcuts\`. Un
   nom libre est choisi si besoin.
4. Le journal reçoit une ligne `done`.
5. La configuration est enregistrée. Si l'enregistrement échoue, le raccourci est
   aussitôt remis sur le bureau.

Le raccourci retourne sur le bureau, sous un nom libre et sans jamais rien écraser,
dans chacun de ces cas :

- « Restaurer sur le bureau » : l'élément reste dans le container comme simple
  référence ;
- « Retirer du container » ;
- suppression du container ;
- menu de la zone de notification « Restaurer sur le bureau les raccourcis rangés ».

Au démarrage, une réconciliation répare les opérations interrompues :

- un fichier de `shortcuts\` qu'aucun élément ne référence est remis sur le bureau ;
- un élément rangé dont le fichier stocké a disparu, mais dont le raccourci est
  présent sur le bureau, redevient une référence.

Les applications, documents et dossiers ne sont jamais déplacés.

## Tests

- **Unitaires** :
  - aller-retour du JSON ;
  - valeurs par défaut et identifiants en double ;
  - grille invalide refusée ;
  - écriture atomique et `.bak` ;
  - récupération après corruption ;
  - premier démarrage ;
  - limite des sauvegardes ;
  - éligibilité ;
  - noms libres ;
  - déplacement puis restauration sans écrasement ;
  - réconciliation.
- **Automatisés (instance isolée)** :
  - redémarrage avec conservation de tout l'état ;
  - fichier corrompu remplacé par `.bak` ;
  - mode Organisation sur un **faux bureau** (`NEST_DESKTOP_DIR`, accepté seulement
    en mode test) : rangement, lancement depuis le stockage, redémarrage,
    restauration, suppression du container, orphelin.

  Le vrai bureau n'est jamais utilisé par les tests.
- **En attente de test manuel** :
  - mode Organisation sur le vrai bureau, avec sa confirmation ;
  - affichage du message de récupération au démarrage.
