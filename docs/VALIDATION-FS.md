# Validation — Intégration au système de fichiers Windows

Environnement : Windows 11 Home 10.0.26300, volume C: NTFS, build Release
(`target\t\release\nest.exe`), shell alternatif (rs-desktop). Tests sur **instances
isolées** (dossier de données temporaire). Dossiers de test dans
`%TEMP%\nest-fs-base`, jamais sur le bureau réel. L'instance NEST de l'utilisateur et
sa configuration n'ont pas été modifiées (empreinte de `containers.json` identique
avant et après).

## Diagnostic du problème signalé (`__JEUX`)

| Constat | Source |
| --- | --- |
| L'élément `__JEUX` du container Gaming référence `C:\Users\User\Desktop\__JEUX` | `containers.json` |
| Ce chemin n'existe plus ; le dossier est dans `C:\Users\User\Documents\Sauvegarde-Du-Bureau\__JEUX` avec son contenu | PowerShell |
| `Sauvegarde-Du-Bureau` créé à 08:52:57 ; à 08:53:23 (07:53:23 UTC), un glisser de 30 éléments depuis un gestionnaire de fichiers survole un container sans y être déposé | horodatages, `nest.log` |
| Aucune opération de NEST sur ces dossiers : pas de journal Organisation, aucun code qui déplace un dossier | journal, code |
| NEST continuait d'afficher l'élément comme valide, et Word ne trouvait plus le dossier à l'ancien emplacement | — |

Cause : un déplacement fait hors de NEST. NEST ne détectait pas les chemins devenus
invalides et ne savait pas suivre un original déplacé.

## Tests T01 – T10

| Test | Moyen | Résultat |
| --- | --- | --- |
| T01 Créer `__Jeux` depuis NEST | `new-folder` (même code que « Nouveau dossier… ») | ✅ dossier créé, élément ajouté avec son identité |
| T02 Existence physique | `Get-Item` (PowerShell) | ✅ |
| T03 Enregistrer un DOCX depuis Word | Word (instance invisible distincte, COM `SaveAs2`) | ✅ `Rapport NEST.docx` créé dans le dossier |
| T04 Apparition dans NEST | `list`, contenu du dossier | ✅ dossier valide. NEST affiche le dossier, pas son contenu : le DOCX se trouve dans le dossier ouvert depuis NEST |
| T05 Modification externe | Word rouvre et enregistre ; fichier texte écrit par PowerShell | ✅ fichiers modifiés, élément toujours valide |
| T06 Renommer le dossier depuis NEST | `rename-disk` (« Renommer sur le disque… ») | ✅ renommé sur le disque, élément mis à jour ; un nom existant est refusé (test unitaire) |
| T07 Déplacer le rattachement vers un autre container | `move-to` | ✅ |
| T08 Redémarrer NEST | `save`, `quit`, relance | ✅ chemins, identités et état « introuvable » recalculé |
| T09 NEST arrêté, accès depuis Windows | `Get-ChildItem`, `cmd dir` | ✅ dossier et fichiers accessibles |
| T10 Retirer le dossier du container | `remove` | ✅ dossier et contenu intacts |

## Synchronisation avec les changements faits hors de NEST

| Cas | Résultat |
| --- | --- |
| Dossier renommé par PowerShell pendant que NEST tourne | ✅ suivi automatiquement ; le renommage n'est pas bloqué par NEST |
| Dossier déplacé vers un autre dossier, même volume (scénario `__JEUX`) | ✅ suivi automatiquement |
| Éléments copiés ailleurs puis originaux supprimés (identité perdue) | ✅ signalés introuvables, pastille « ! » (capture) |
| « Indiquer le nouvel emplacement » sur l'un d'eux | ✅ rattaché, et 2 voisins retrouvés dans le nouveau dossier rattachés ; l'élément réellement supprimé reste signalé |
| Copier le chemin | ✅ chemin physique dans le presse-papiers (contenu précédent du presse-papiers restauré après le test) |
| Identité suivie après renommage, déplacement, suppression | ✅ test unitaire sur NTFS |

## Migration sur une copie de la configuration réelle

Copie de `%LOCALAPPDATA%\NEST\containers.json` chargée par une instance isolée :

- 17 éléments chargés sans erreur, sans identité (format précédent) ;
- 16 signalés introuvables, `__PROJETS` présent et identifié ;
- « Indiquer le nouvel emplacement » de `__JEUX` vers
  `Documents\Sauvegarde-Du-Bureau\__JEUX` rattache 1 + 12 éléments ;
- même action sur `Steam` (ancien bureau public) : 1 + 2 éléments ;
- 0 élément introuvable, aucun fichier déplacé, configuration réelle inchangée.

## Non-régression

132 tests (11 nouveaux), `cargo clippy -D warnings` propre, sonde runtime 0 échec,
glisser-déposer externe et interne, CPU au repos 0,0 ms sur 10 s, objets GDI / USER
stables. Le démarrage (≈ 45 ms) correspond à celui de la référence du lot 3
(`4b44747`), mesurée au même moment (44 à 60 ms).

## Tests manuels restant à effectuer

- [ ] Word, Excel, Bloc-notes : « Enregistrer sous » et « Ouvrir » vers un dossier
      créé ou rattaché par NEST, dans les vraies boîtes de dialogue.
- [ ] Explorateur Windows et Rust Explorer : ouvrir un dossier depuis NEST
      (double-clic, « Ouvrir l'emplacement »), le renommer ou le déplacer, puis
      vérifier que NEST suit.
- [ ] Menu réel : « Nouveau dossier… », « Indiquer le nouvel emplacement… » avec la
      proposition de rattachement, « Copier le chemin », « Renommer sur le disque… »,
      « Supprimer du disque… » (Corbeille, non exécuté pendant les tests pour ne pas
      remplir la Corbeille de l'utilisateur).
- [ ] Glisser-déposer réel depuis l'Explorateur et Rust Explorer vers NEST.
- [ ] Rattacher les éléments de la configuration réelle (2 actions suffisent, voir
      ci-dessus).
