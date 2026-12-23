use crate::utils::Result;

/// Show a desktop notification for a new email.
/// Honors privacy settings by allowing body/snippet suppression.
pub fn notify_new_email(app_name: &str, title: &str, body: &str, privacy_mode: bool) -> Result<()> {
    let body = if privacy_mode {
        "New message".to_string()
    } else {
        // Truncate long bodies.
        let collapsed: String = body.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.len() > 140 {
            let mut end = 140;
            while !collapsed.is_char_boundary(end) {
                end -= 1;
            }
            format!("{}…", &collapsed[..end])
        } else {
            collapsed
        }
    };

    notify_rust::Notification::new()
        .appname(app_name)
        .summary(title)
        .body(&body)
        .show()
        .map_err(|e| crate::utils::StrikerError::Other(format!("notification failed: {}", e)))?;
    Ok(())
}
