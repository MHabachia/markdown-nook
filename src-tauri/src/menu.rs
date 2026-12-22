use tauri::menu::{Menu, MenuBuilder, MenuItem, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Wry};

use crate::texts::Texts;

pub const QUIT: &str = "quit";

pub fn build(app: &AppHandle, texts: &Texts) -> tauri::Result<Menu<Wry>> {
    // Das vordefinierte "Beenden" schließt auf macOS sofort, ohne nach
    // ungespeicherten Änderungen zu fragen. Deshalb ein eigener Eintrag.
    let quit = item(app, QUIT, texts.quit, "CmdOrCtrl+Q")?;
    let settings = item(app, "settings", texts.settings, "CmdOrCtrl+,")?;

    let file = SubmenuBuilder::new(app, texts.file)
        .item(&item(app, "new", texts.new, "CmdOrCtrl+N")?)
        .item(&item(app, "open", texts.open, "CmdOrCtrl+O")?)
        .item(&item(app, "import", texts.import, "CmdOrCtrl+Shift+I")?)
        .separator()
        .item(&item(app, "save", texts.save, "CmdOrCtrl+S")?)
        .item(&item(app, "save-as", texts.save_as, "CmdOrCtrl+Shift+S")?);
    #[cfg(not(target_os = "macos"))]
    let file = file.separator().item(&settings).separator().item(&quit);

    let edit = SubmenuBuilder::new(app, texts.edit);
    // Unter Windows gibt es diese Einträge nicht, dort übernimmt der Editor Strg+Z.
    #[cfg(target_os = "macos")]
    let edit = edit
        .undo_with_text(texts.undo)
        .redo_with_text(texts.redo)
        .separator();
    let edit = edit
        .cut_with_text(texts.cut)
        .copy_with_text(texts.copy)
        .paste_with_text(texts.paste)
        .select_all_with_text(texts.select_all);

    let view = SubmenuBuilder::new(app, texts.view).item(&item(
        app,
        "toggle-preview",
        texts.toggle_preview,
        "CmdOrCtrl+Shift+P",
    )?);

    let menu = MenuBuilder::new(app);
    #[cfg(target_os = "macos")]
    let menu = menu.item(
        &SubmenuBuilder::new(app, "Markdown Nook")
            .item(&settings)
            .separator()
            .hide_with_text(texts.hide)
            .separator()
            .item(&quit)
            .build()?,
    );
    menu.item(&file.build()?)
        .item(&edit.build()?)
        .item(&view.build()?)
        .build()
}

fn item(app: &AppHandle, id: &str, text: &str, accelerator: &str) -> tauri::Result<MenuItem<Wry>> {
    MenuItemBuilder::with_id(id, text)
        .accelerator(accelerator)
        .build(app)
}
