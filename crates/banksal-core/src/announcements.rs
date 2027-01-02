use serde::{Deserialize, Serialize};
use url::Url;

pub const ANNOUNCEMENT_PLATFORM_ANDROID: &str = "android";
pub const ANNOUNCEMENT_PLATFORM_DESKTOP: &str = "desktop";
pub const ANNOUNCEMENT_PLATFORM_WEB: &str = "web";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AnnouncementSeverity {
    #[default]
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AnnouncementKind {
    #[default]
    General,
    Maintenance,
    Migration,
    Release,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Announcement {
    pub id: i64,
    pub title_en: String,
    pub title_id: String,
    pub body_en: String,
    pub body_id: String,
    pub severity: AnnouncementSeverity,
    pub kind: AnnouncementKind,
    pub action_label: String,
    pub action_url: String,
    pub new_server_url: String,
    pub pinned: bool,
    pub dismissible: bool,
    pub starts_at: Option<i64>,
    pub expires_at: Option<i64>,
    pub published_at: Option<i64>,
    pub updated_at: i64,
    pub is_read: bool,
    pub is_dismissed: bool,
}

impl Default for Announcement {
    fn default() -> Self {
        Self {
            id: 0,
            title_en: String::new(),
            title_id: String::new(),
            body_en: String::new(),
            body_id: String::new(),
            severity: AnnouncementSeverity::Info,
            kind: AnnouncementKind::General,
            action_label: String::new(),
            action_url: String::new(),
            new_server_url: String::new(),
            pinned: false,
            dismissible: true,
            starts_at: None,
            expires_at: None,
            published_at: None,
            updated_at: 0,
            is_read: false,
            is_dismissed: false,
        }
    }
}

impl Announcement {
    pub fn localized_title(&self, en: bool) -> &str {
        if en {
            if !self.title_en.trim().is_empty() {
                self.title_en.trim()
            } else {
                self.title_id.trim()
            }
        } else if !self.title_id.trim().is_empty() {
            self.title_id.trim()
        } else {
            self.title_en.trim()
        }
    }

    pub fn localized_body(&self, en: bool) -> &str {
        if en {
            if !self.body_en.trim().is_empty() {
                self.body_en.trim()
            } else {
                self.body_id.trim()
            }
        } else if !self.body_id.trim().is_empty() {
            self.body_id.trim()
        } else {
            self.body_en.trim()
        }
    }

    pub fn safe_action_url(&self) -> Option<String> {
        validate_https_url(&self.action_url)
    }

    pub fn safe_new_server_url(&self) -> Option<String> {
        if self.kind != AnnouncementKind::Migration {
            return None;
        }
        validate_https_url(&self.new_server_url)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AnnouncementsResponse {
    pub announcements: Vec<Announcement>,
    pub unread_count: u32,
}

/// Validates external URLs for announcements so only clean `https://` targets are offered.
pub fn validate_https_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let host = parsed.host_str()?;
    if host.is_empty() {
        return None;
    }
    Some(parsed.as_str().trim_end_matches('/').to_string())
}

/// Extracts complete SSE `data:` payloads from a buffered chunk, returning parsed events and remainder.
pub fn drain_sse_data_events(buffer: &mut String) -> Vec<String> {
    let normalized = buffer.replace("\r\n", "\n");
    let mut events = Vec::new();
    let mut consumed = 0usize;

    while let Some(rel_end) = normalized[consumed..].find("\n\n") {
        let frame = &normalized[consumed..consumed + rel_end];
        consumed += rel_end + 2;
        let mut data_lines = Vec::new();
        for line in frame.lines() {
            if let Some(rest) = line.strip_prefix("data:") {
                data_lines.push(rest.trim_start());
            }
        }
        if !data_lines.is_empty() {
            events.push(data_lines.join("\n"));
        }
    }

    *buffer = normalized[consumed..].to_string();
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_text_falls_back_cleanly() {
        let a = Announcement {
            title_id: "Migrasi server".into(),
            body_en: "Server moves tomorrow.".into(),
            ..Default::default()
        };
        assert_eq!(a.localized_title(true), "Migrasi server");
        assert_eq!(a.localized_title(false), "Migrasi server");
        assert_eq!(a.localized_body(true), "Server moves tomorrow.");
        assert_eq!(a.localized_body(false), "Server moves tomorrow.");
    }

    #[test]
    fn validates_https_and_rejects_unsafe_urls() {
        assert_eq!(
            validate_https_url("https://music.example.com/"),
            Some("https://music.example.com".to_string())
        );
        assert!(validate_https_url("http://music.example.com").is_none());
        assert!(validate_https_url("javascript:alert(1)").is_none());
        assert!(validate_https_url("data:text/html,hi").is_none());
        assert!(validate_https_url("https://user:pass@example.com").is_none());
    }

    #[test]
    fn new_server_url_only_allowed_for_migration_kind() {
        let general = Announcement {
            kind: AnnouncementKind::General,
            new_server_url: "https://new.example.com".into(),
            ..Default::default()
        };
        assert!(general.safe_new_server_url().is_none());

        let migration = Announcement {
            kind: AnnouncementKind::Migration,
            new_server_url: "https://new.example.com".into(),
            ..Default::default()
        };
        assert_eq!(
            migration.safe_new_server_url(),
            Some("https://new.example.com".to_string())
        );
    }

    #[test]
    fn parses_sse_frames_and_keeps_incomplete_tail() {
        let mut buf = "event: ping\ndata: {\"id\":1}\n\n: heartbeat\n\ndata: line1\ndata: line2\n\ndata: {\"id\":".to_string();
        let events = drain_sse_data_events(&mut buf);
        assert_eq!(events, vec!["{\"id\":1}", "line1\nline2"]);
        assert_eq!(buf, "data: {\"id\":");
    }
}
