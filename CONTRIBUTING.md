# Contribuer à NEST

## Principes

- Code applicatif 100 % Rust ; Win32, Direct2D et DirectWrite. Pas d'Electron, de
  WebView, de serveur, de télémétrie ni de scrutation permanente.
- Un élément de container est une référence : NEST ne supprime ni ne déplace jamais
  un fichier, un raccourci ou une application sans action explicite de l'utilisateur.
- Aucune modification du registre, du shell ou des réglages système sans
  autorisation explicite de l'utilisateur.

## Avant chaque commit

```powershell
cargo fmt --all
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

La CI GitHub Actions ([.github/workflows/ci.yml](.github/workflows/ci.yml)) exécute
les mêmes vérifications sur un runner Windows pour chaque push et pull request vers
`master`.

## Tests d'interface

Les tests qui ouvrent des fenêtres se font sur une **instance isolée**
(`tests\run-automation.ps1`, `tests\measure.ps1`), jamais sur l'instance NEST
utilisée au quotidien. Ils ne tournent pas dans la CI.

Un comportement qui dépend d'un geste réel (souris, clavier, Narrateur, DPI réel)
n'est considéré comme validé qu'après un test manuel ; le noter dans
`docs/VALIDATION-*.md`.

## Commits et versions

- Un commit cohérent par lot de travail, message en anglais à l'impératif.
- Mettre à jour [CHANGELOG.md](CHANGELOG.md) (section « Non publié ») et la
  documentation concernée.
- Versions : [SemVer](https://semver.org/lang/fr/), tags `vX.Y.Z`.
- Pas de force push sur la branche principale.
