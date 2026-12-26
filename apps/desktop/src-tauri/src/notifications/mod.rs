use tracing::warn;

/// Cross-platform native desktop notification dispatcher.
pub fn notifications_supported() -> bool {
    cfg!(any(target_os = "windows", target_os = "macos"))
}

fn sanitize_text(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_control())
        .take(240)
        .collect()
}

/// Dispatches an OS-native notification asynchronously without blocking the caller.
pub fn send_native_notification(title: &str, body: &str) {
    let clean_title = sanitize_text(title);
    let clean_body = sanitize_text(body);

    #[cfg(target_os = "windows")]
    {
        let escaped_title = clean_title.replace('\'', "''").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let escaped_body = clean_body.replace('\'', "''").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let script = format!(
            "$xml = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType, Windows.UI.Notifications, ContentType = WindowsRuntime]::ToastText02); \
             $texts = $xml.GetElementsByTagName('text'); \
             $texts.Item(0).AppendChild($xml.CreateTextNode('{escaped_title}')) | Out-Null; \
             $texts.Item(1).AppendChild($xml.CreateTextNode('{escaped_body}')) | Out-Null; \
             $toast = [Windows.UI.Notifications.ToastNotification, Windows.UI.Notifications, ContentType = WindowsRuntime]::new($xml); \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('com.tabbit.desktop').Show($toast)"
        );

        tauri::async_runtime::spawn(async move {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let res = tokio::task::spawn_blocking(move || {
                std::process::Command::new("powershell.exe")
                    .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
            })
            .await;
            if let Err(err) = res {
                warn!("Windows notification task failed: {err}");
            }
        });
    }

    #[cfg(target_os = "macos")]
    {
        let escaped_title = clean_title.replace('\\', "\\\\").replace('"', "\\\"");
        let escaped_body = clean_body.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "display notification \"{escaped_body}\" with title \"Tabbit\" subtitle \"{escaped_title}\""
        );

        tauri::async_runtime::spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                std::process::Command::new("osascript")
                    .args(["-e", &script])
                    .output()
            })
            .await;
            if let Err(err) = res {
                warn!("macOS notification task failed: {err}");
            }
        });
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (clean_title, clean_body);
    }
}
