//! Context menu of an item (right-click on a cell).
//!
//! Every action works on the reference stored by NEST unless its label says
//! otherwise: "Retirer du container" never deletes, moves nor renames the
//! original, and "Renommer dans NEST" only changes the name shown in the
//! container. The actions that touch the disk are explicit and separate:
//! "Renommer sur le disque…" (never over an existing name) and "Supprimer
//! du disque…" (Recycle Bin, after a confirmation).

use std::path::Path;

use crate::app::{self, MenuEntry};
use crate::container::item::{ItemId, ItemKind};
use crate::container::model::ContainerId;

use super::fsref;

const OPEN: u32 = 400;
const LOCATION: u32 = 401;
const RENAME: u32 = 402;
const REMOVE: u32 = 403;
const RESTORE: u32 = 404;
const PROPERTIES: u32 = 405;
const ORGANIZE: u32 = 406;
const COPY_PATH: u32 = 407;
const RELINK: u32 = 408;
const RENAME_DISK: u32 = 409;
const DELETE_DISK: u32 = 410;
const MISSING: u32 = 411;
const MOVE_BASE: u32 = 500;

/// Most items opened at once from a multi-selection.
const MAX_OPEN: usize = 16;

pub fn show(id: ContainerId, item: ItemId) {
    // Paths may have changed in another window since the last check.
    app::check_paths();
    let items = app::selection_for(id, item);
    let Some(first) = app::item(item) else { return };
    let multi = items.len() > 1;
    let file_system = super::launch::is_file_system(first.effective_path());
    let tracked = first.is_tracked();
    let present = !first.missing;
    let others: Vec<(ContainerId, String)> = app::containers()
        .into_iter()
        .filter(|(c, _)| *c != id)
        .collect();
    let move_entries: Vec<MenuEntry> = others
        .iter()
        .enumerate()
        .map(|(i, (_, title))| MenuEntry::item(MOVE_BASE + i as u32, title.clone()))
        .collect();
    let single = |on: bool, id: u32, label: &str| {
        if on && !multi {
            MenuEntry::item(id, label)
        } else {
            MenuEntry::disabled(id, label)
        }
    };
    let mut entries = Vec::new();
    if first.missing && !multi {
        entries.push(MenuEntry::disabled(
            MISSING,
            "Original introuvable (déplacé, renommé ou supprimé)",
        ));
        entries.push(single(tracked, RELINK, "Indiquer le nouvel emplacement…"));
        entries.push(MenuEntry::separator());
    }
    entries.extend([
        MenuEntry::item(
            OPEN,
            if multi {
                format!("Ouvrir ({} éléments)", items.len().min(MAX_OPEN))
            } else {
                "Ouvrir".to_string()
            },
        ),
        single(file_system && present, LOCATION, "Ouvrir l'emplacement"),
        if file_system {
            MenuEntry::item(
                COPY_PATH,
                if multi {
                    format!("Copier les chemins ({} éléments)", items.len())
                } else {
                    "Copier le chemin".to_string()
                },
            )
        } else {
            MenuEntry::disabled(COPY_PATH, "Copier le chemin")
        },
        MenuEntry::separator(),
        single(true, RENAME, "Renommer dans NEST…"),
        MenuEntry::submenu("Déplacer vers un autre container", move_entries),
        MenuEntry::item(
            REMOVE,
            if multi {
                format!("Retirer du container ({} éléments)", items.len())
            } else {
                "Retirer du container".to_string()
            },
        ),
    ]);
    if first.organized.is_some() && !multi {
        entries.push(MenuEntry::item(RESTORE, "Restaurer sur le bureau"));
    } else if !multi && app::can_organize(item) {
        entries.push(MenuEntry::item(
            ORGANIZE,
            "Ranger dans NEST (retirer du bureau)…",
        ));
    }
    if !first.missing {
        entries.push(MenuEntry::separator());
        entries.push(single(tracked, RENAME_DISK, "Renommer sur le disque…"));
        entries.push(single(tracked, DELETE_DISK, "Supprimer du disque…"));
    }
    if tracked && !first.missing && !multi {
        // Re-link a present item too (e.g. to point at another copy).
        entries.push(MenuEntry::item(RELINK, "Changer l'emplacement référencé…"));
    }
    entries.push(MenuEntry::separator());
    entries.push(single(present, PROPERTIES, "Propriétés"));

    let Some(choice) = app::track_menu(&entries) else {
        return;
    };
    match choice {
        OPEN => {
            if multi {
                for i in items.iter().take(MAX_OPEN) {
                    if let Some(it) = app::item(*i) {
                        super::launch::open(it.effective_path());
                    }
                }
            } else {
                app::open_item(item);
            }
        }
        LOCATION => {
            super::launch::open_location(first.effective_path());
        }
        COPY_PATH => {
            let text = paths_text(&items);
            if !fsref::copy_text(&text) {
                app::error(
                    "Copie impossible",
                    "Le presse-papiers est occupé par une autre application.",
                );
            }
        }
        RELINK => relink(item),
        RENAME => {
            let current = first.display_name().to_string();
            if let Some(name) = crate::ui::dialog::ask(
                None,
                "Renommer dans NEST",
                "Nom affiché dans le container (l'original n'est pas renommé ; vide = nom d'origine) :",
                &current,
            ) {
                app::rename_item(item, &name);
            }
        }
        RENAME_DISK => rename_on_disk(item),
        DELETE_DISK => delete_from_disk(id, item),
        REMOVE => {
            app::remove_items(id, &items);
        }
        RESTORE => match app::restore_item(item) {
            Ok(path) => tracing::info!("restored to {path:?}"),
            Err(e) => app::error(
                "Restauration impossible",
                &format!("Le raccourci n'a pas pu être remis sur le bureau :\n{e}"),
            ),
        },
        ORGANIZE => {
            let text = format!(
                "Le fichier raccourci sera DÉPLACÉ du bureau vers le dossier de NEST :\n{}\n\n\
                 • il disparaît du bureau et reste disponible dans ce container ;\n\
                 • l'application ou le fichier ciblé n'est pas touché ;\n\
                 • l'opération est enregistrée dans un journal ;\n\
                 • « Restaurer sur le bureau », retirer l'élément ou supprimer le container le remettent sur le bureau.",
                super::organize::store_dir().display()
            );
            if crate::ui::dialog::confirm(
                None,
                &format!("Ranger « {} » dans NEST ?", first.display_name()),
                &text,
                "Ranger",
            ) {
                if let Err(e) = app::organize_item(item) {
                    app::error(
                        "Rangement impossible",
                        &format!("Le raccourci n'a pas été rangé :\n{e}"),
                    );
                }
            }
        }
        PROPERTIES => {
            super::launch::properties(first.effective_path());
        }
        c if c >= MOVE_BASE && ((c - MOVE_BASE) as usize) < others.len() => {
            let dst = others[(c - MOVE_BASE) as usize].0;
            app::move_items_to(&items, dst);
        }
        _ => {}
    }
}

/// Physical paths of items, one per line (what "Copier le chemin" puts on
/// the clipboard).
pub fn paths_text(items: &[ItemId]) -> String {
    items
        .iter()
        .filter_map(|i| app::item(*i))
        .map(|it| it.effective_path().to_string())
        .filter(|p| super::launch::is_file_system(p))
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Opening an item whose original cannot be found.
pub fn offer_relink(item: ItemId) {
    let Some(it) = app::item(item) else { return };
    let text = format!(
        "{}\n\nCe chemin n'existe plus : l'original a été déplacé, renommé ou supprimé en dehors \
         de NEST (vers un autre volume ou dans la Corbeille, NEST ne peut pas le suivre).\n\n\
         Indiquez son nouvel emplacement, ou retirez l'élément du container (clic droit › \
         Retirer du container).",
        it.target
    );
    if crate::ui::dialog::confirm(
        None,
        &format!("« {} » est introuvable", it.display_name()),
        &text,
        "Indiquer l'emplacement…",
    ) {
        relink(item);
    }
}

/// Choose the new location of an item, then offer to re-attach the other
/// missing items that were in the same folder and are found in the new one.
pub fn relink(item: ItemId) {
    let Some(it) = app::item(item) else { return };
    if !it.is_tracked() {
        return;
    }
    let folder = it.kind == ItemKind::Folder;
    let initial = fsref::nearest_existing_dir(&it.target);
    let title = format!("NEST — Nouvel emplacement de « {} »", it.display_name());
    let Some(picked) = super::dialogs::pick_one(folder, &title, initial.as_deref()) else {
        return;
    };
    app::relink_items(&[(item, picked.target.clone())]);
    relink_siblings(item, &it.target, &picked.target, true);
}

/// After `item` moved from `old` to `new`: the other missing items of the
/// same old folder found in the new folder. `ask`: confirm first.
pub fn relink_siblings(item: ItemId, old: &str, new: &str, ask: bool) -> usize {
    let (Some(old_parent), Some(new_parent)) = (Path::new(old).parent(), Path::new(new).parent())
    else {
        return 0;
    };
    let found = app::relink_candidates(item, old_parent, new_parent);
    if found.is_empty() {
        return 0;
    }
    if ask {
        let mut list: Vec<String> = found
            .iter()
            .take(8)
            .map(|(_, p)| {
                format!(
                    "• {}",
                    Path::new(p)
                        .file_name()
                        .map_or(p.clone(), |n| n.to_string_lossy().into_owned())
                )
            })
            .collect();
        if found.len() > 8 {
            list.push(format!("… et {} autre(s)", found.len() - 8));
        }
        let text = format!(
            "Ils se trouvaient aussi dans :\n{}\n\net existent maintenant dans :\n{}\n\n{}\n\n\
             Seules les références de NEST changent : aucun fichier n'est déplacé.",
            old_parent.display(),
            new_parent.display(),
            list.join("\n")
        );
        let title = format!(
            "{} autre(s) élément(s) introuvable(s) retrouvé(s)",
            found.len()
        );
        if !crate::ui::dialog::confirm(None, &title, &text, "Rattacher") {
            return 0;
        }
    }
    app::relink_items(&found)
}

fn rename_on_disk(item: ItemId) {
    let Some(it) = app::item(item) else { return };
    let current = Path::new(&it.target)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(name) = crate::ui::dialog::ask(
        None,
        "Renommer sur le disque",
        &format!(
            "Nouveau nom du fichier ou dossier Windows (dans {}). Les applications verront ce nouveau nom ; un nom déjà utilisé est refusé :",
            Path::new(&it.target).parent().map(|p| p.display().to_string()).unwrap_or_default()
        ),
        &current,
    ) else {
        return;
    };
    if let Err(e) = rename_item_on_disk(item, &name) {
        app::error("Renommage impossible", &e);
    }
}

/// Rename the original of a tracked item; every item at or below it follows.
pub fn rename_item_on_disk(item: ItemId, name: &str) -> Result<String, String> {
    let it = app::item(item).ok_or("élément introuvable")?;
    if !it.is_tracked() || it.missing {
        return Err("Cet élément ne correspond pas à un fichier ou dossier existant.".into());
    }
    if name.trim()
        == Path::new(&it.target)
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default()
    {
        return Ok(it.target);
    }
    let new = fsref::rename_on_disk(&it.target, name)?;
    let new = new.display().to_string();
    let n = app::rebase_items(&it.target, &new);
    tracing::info!(
        "renamed on disk by NEST: {:?} -> {new:?} ({n} item(s) updated)",
        it.target
    );
    Ok(new)
}

fn delete_from_disk(id: ContainerId, item: ItemId) {
    let Some(it) = app::item(item) else { return };
    let what = if it.kind == ItemKind::Folder {
        "le dossier et tout son contenu sont envoyés"
    } else {
        "le fichier est envoyé"
    };
    let text = format!(
        "{}\n\nCette action agit sur le disque : {what} à la Corbeille de Windows \
         (récupérable), puis l'élément est retiré du container. Si ce volume n'a pas de \
         Corbeille, Windows demandera confirmation avant une suppression définitive.\n\n\
         Pour retirer seulement l'élément de NEST, sans toucher au disque, utilisez \
         « Retirer du container ».",
        it.target
    );
    if !crate::ui::dialog::confirm_danger(
        None,
        &format!("Supprimer « {} » du disque ?", it.display_name()),
        &text,
        "Envoyer à la Corbeille",
    ) {
        return;
    }
    match fsref::recycle(&it.target) {
        Ok(()) => {
            tracing::info!("sent to the Recycle Bin by NEST: {:?}", it.target);
            app::remove_items(id, &[item]);
        }
        Err(e) => app::error(
            "Suppression impossible",
            &format!("{}\n\nRien n'a été supprimé ({e}).", it.target),
        ),
    }
}

/// "Nouveau dossier…" of the container menu: a real folder, created where
/// the user chooses (the desktop by default), then referenced.
pub fn new_folder(id: ContainerId, slot: Option<usize>) {
    let initial = super::organize::desktop_dir();
    let Some(parent) = super::dialogs::pick_one(
        true,
        "NEST — Où créer le nouveau dossier ?",
        initial.as_deref(),
    ) else {
        return;
    };
    let Some(name) = crate::ui::dialog::ask(
        None,
        "Nouveau dossier",
        &format!("Nom du dossier à créer dans {} :", parent.target),
        "Nouveau dossier",
    ) else {
        return;
    };
    match app::create_folder_in(id, slot, &parent.target, &name) {
        Ok(_) => {}
        Err(fsref::CreateError::Exists(path)) => {
            let text = format!(
                "{}\n\nCe nom est déjà utilisé : rien n'a été créé ni modifié. Ajouter l'élément \
                 existant au container ?",
                path.display()
            );
            if crate::ui::dialog::confirm(None, "Ce nom existe déjà", &text, "Ajouter l'existant")
            {
                app::add_paths(
                    id,
                    slot,
                    vec![super::dragdrop::DroppedItem {
                        target: path.display().to_string(),
                        is_dir: path.is_dir(),
                        name: None,
                    }],
                );
            }
        }
        Err(fsref::CreateError::Other(e)) => app::error(
            "Création impossible",
            &format!("Le dossier n'a pas été créé :\n{e}"),
        ),
    }
}
