//! Context menu of an item (right-click on a cell).
//!
//! Every action works on the reference stored by NEST: "Retirer du
//! container" never deletes, moves nor renames the original file, and
//! "Renommer dans NEST" only changes the name shown in the container.

use crate::app::{self, MenuEntry};
use crate::container::item::ItemId;
use crate::container::model::ContainerId;

const OPEN: u32 = 400;
const LOCATION: u32 = 401;
const RENAME: u32 = 402;
const REMOVE: u32 = 403;
const RESTORE: u32 = 404;
const PROPERTIES: u32 = 405;
const ORGANIZE: u32 = 406;
const MOVE_BASE: u32 = 500;

/// Most items opened at once from a multi-selection.
const MAX_OPEN: usize = 16;

pub fn show(id: ContainerId, item: ItemId) {
    let items = app::selection_for(id, item);
    let Some(first) = app::item(item) else { return };
    let multi = items.len() > 1;
    let file_system = super::launch::is_file_system(first.effective_path());
    let others: Vec<(ContainerId, String)> = app::containers()
        .into_iter()
        .filter(|(c, _)| *c != id)
        .collect();
    let move_entries: Vec<MenuEntry> = others
        .iter()
        .enumerate()
        .map(|(i, (_, title))| MenuEntry::item(MOVE_BASE + i as u32, title.clone()))
        .collect();
    let mut entries = vec![
        MenuEntry::item(
            OPEN,
            if multi {
                format!("Ouvrir ({} éléments)", items.len().min(MAX_OPEN))
            } else {
                "Ouvrir".to_string()
            },
        ),
        if file_system && !multi {
            MenuEntry::item(LOCATION, "Ouvrir l'emplacement")
        } else {
            MenuEntry::disabled(LOCATION, "Ouvrir l'emplacement")
        },
        MenuEntry::separator(),
        if multi {
            MenuEntry::disabled(RENAME, "Renommer dans NEST…")
        } else {
            MenuEntry::item(RENAME, "Renommer dans NEST…")
        },
        MenuEntry::submenu("Déplacer vers un autre container", move_entries),
        MenuEntry::item(
            REMOVE,
            if multi {
                format!("Retirer du container ({} éléments)", items.len())
            } else {
                "Retirer du container".to_string()
            },
        ),
    ];
    if first.organized.is_some() && !multi {
        entries.push(MenuEntry::item(RESTORE, "Restaurer sur le bureau"));
    } else if !multi && app::can_organize(item) {
        entries.push(MenuEntry::item(
            ORGANIZE,
            "Ranger dans NEST (retirer du bureau)…",
        ));
    }
    entries.push(MenuEntry::separator());
    entries.push(if multi {
        MenuEntry::disabled(PROPERTIES, "Propriétés")
    } else {
        MenuEntry::item(PROPERTIES, "Propriétés")
    });

    let Some(choice) = app::track_menu(&entries) else {
        return;
    };
    match choice {
        OPEN => {
            for i in items.iter().take(MAX_OPEN) {
                if let Some(it) = app::item(*i) {
                    super::launch::open(it.effective_path());
                }
            }
        }
        LOCATION => {
            super::launch::open_location(first.effective_path());
        }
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
