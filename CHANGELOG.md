# Changelog

Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/),
versionnement [SemVer](https://semver.org/lang/fr/).

## [0.1.0] — 2026-12-17 — Foundation

### Ajouté
- Projet Rust (`windows` 0.58, `tracing`), build Release optimisé (LTO, strip).
- Containers en fenêtres natives HWND indépendantes : création, suppression (avec
  confirmation), duplication.
- Intégration au bureau : containers ancrés juste au-dessus de la fenêtre bureau,
  derrière toutes les applications ; absents de la barre des tâches et d'Alt+Tab ;
  jamais activés (ne volent pas le focus).
- Mode compatibilité (`HWND_BOTTOM`) quand aucune fenêtre bureau n'est trouvée.
- Gestion de Win+D par `SetWinEventHook` (premier plan) et du redémarrage du shell
  (`TaskbarCreated`).
- Déplacement libre au pixel près, redimensionnement par bords et coins (natifs),
  chevauchement, ordre de superposition entre containers (clic, menu).
- Minimisation au titre (bouton ou double-clic), restauration de la hauteur
  précédente ; verrouillage indépendant.
- Icône de notification et menu général ; menu contextuel par container.
- Repositionnement des containers inaccessibles après changement d'affichage ou
  sortie de veille.
- DPI per-monitor v2.
- Icône NEST générée en code (cadre + module), lisible en 16 px.
- Journal local `%LOCALAPPDATA%\NEST\logs\nest.log`, instance unique.
- Sonde de validation runtime `examples/probe.rs`.
- Documentation : `docs/ARCHITECTURE.md`, `docs/VALIDATION-V0.1.md`.

### Limites connues
- Rendu GDI provisoire : emojis monochromes, pas de transparence (Direct2D en V0.2).
- Pas de persistance : deux containers de démonstration à chaque lancement (V0.4).
- Pas encore de renommage ni de contenu (V0.2 / V0.3).
