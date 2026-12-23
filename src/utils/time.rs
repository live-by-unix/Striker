use chrono::{DateTime, Utc};

pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

pub fn now_dt() -> DateTime<Utc> {
    Utc::now()
}

pub fn parse_dt(s: &Option<String>) -> Option<DateTime<Utc>> {
    s.as_deref().and_then(|v| {
        DateTime::parse_from_rfc3339(v)
            .map(|d| d.with_timezone(&Utc))
            .ok()
            .or_else(|| {
                chrono::NaiveDateTime::parse_from_str(v, "%Y-%m-%d %H:%M:%S")
                    .ok()
                    .map(|n| DateTime::from_naive_utc_and_offset(n, Utc))
            })
    })
}

pub fn format_display(dt: &Option<DateTime<Utc>>) -> String {
    match dt {
        Some(d) => {
            let now = Utc::now();
            if d.date_naive() == now.date_naive() {
                d.format("%H:%M").to_string()
            } else if (now - *d).num_days() < 7 {
                d.format("%a").to_string()
            } else {
                d.format("%Y-%m-%d").to_string()
            }
        }
        None => String::new(),
    }
}
