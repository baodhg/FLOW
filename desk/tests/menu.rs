#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use flow_desk::window;
    use tauri::menu::MenuItemKind;
    use tauri::test::{mock_builder, mock_context, noop_assets};

    let app = mock_builder().build(mock_context(noop_assets()))?;
    let menu = window::menu(app.handle())?;
    let submenus = menu.items()?;
    let application = submenus
        .first()
        .and_then(MenuItemKind::as_submenu)
        .ok_or("the application submenu is missing")?;
    let mut quits = Vec::new();
    for item in application.items()? {
        let text = match &item {
            MenuItemKind::Predefined(item) => item.text()?,
            MenuItemKind::MenuItem(item) => item.text()?,
            _ => continue,
        };
        if text.contains("Quit") {
            quits.push(item);
        }
    }
    assert_eq!(quits.len(), 2, "thoát, và dừng mọi agent rồi thoát");
    assert!(
        quits[0]
            .as_menuitem()
            .is_some_and(|item| item.id() == window::QUIT),
        "mục thoát phải đi qua câu hỏi trước khi đóng"
    );
    assert!(
        quits[1]
            .as_menuitem()
            .is_some_and(|item| item.id() == window::STOP_ALL),
        "mục dừng tất cả đứng sau mục thoát"
    );
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {}
