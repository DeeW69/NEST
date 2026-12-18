# Sécurité

## Versions prises en charge

NEST est en développement (versions 0.x). Seule la dernière version de la branche
principale reçoit des correctifs.

## Signaler une vulnérabilité

Ne publiez pas de vulnérabilité dans une issue publique. Utilisez le signalement
privé de GitHub (onglet **Security › Report a vulnerability**) du dépôt, ou contactez
directement son propriétaire via GitHub.

Indiquez la version ou le commit, la version de Windows, les étapes de reproduction
et l'impact observé.

## Périmètre

- NEST fonctionne localement, sans réseau, sans compte et sans droits
  administrateur.
- Données : `%LOCALAPPDATA%\NEST\` (configuration, journaux, raccourcis rangés).
- Le canal d'automatisation de test n'est actif que si la variable d'environnement
  `NEST_AUTOMATION=1` est définie ; il n'accepte que des messages locaux
  (`WM_COPYDATA`).
