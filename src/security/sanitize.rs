use regex_lite::Regex;

/// Sanitize an HTML email body for safe display.
/// Strips <script>, event handlers, javascript: URLs, and optionally remote images.
pub struct SanitizedHtml {
    pub html: String,
    pub remote_urls: Vec<String>,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("invalid regex")
}

/// Remove all matches of `re` from `input`.
fn strip_all(input: &str, re: &Regex) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last = 0;
    for m in re.find_iter(input) {
        out.push_str(&input[last..m.start()]);
        last = m.end();
    }
    out.push_str(&input[last..]);
    out
}

/// Replace each match of `re` using `f(captures)`.
fn replace_all<F: FnMut(&regex_lite::Captures) -> String>(
    input: &str,
    re: &Regex,
    mut f: F,
) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last = 0;
    for caps in re.captures_iter(input) {
        if let Some(m) = caps.get(0) {
            out.push_str(&input[last..m.start()]);
            out.push_str(&f(&caps));
            last = m.end();
        }
    }
    out.push_str(&input[last..]);
    out
}

pub fn sanitize_html(html: &str, block_remote_images: bool) -> SanitizedHtml {
    let mut out = html.to_string();

    out = strip_all(&out, &re(r"(?is)<script[^>]*>.*?</script>"));
    out = strip_all(&out, &re(r"(?is)<style[^>]*>.*?</style>"));
    out = strip_all(&out, &re(r#"(?i)\son\w+\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#));
    out = strip_all(
        &out,
        &re(r#"(?i)(href|src)\s*=\s*["']?\s*javascript:[^"'>\s]*"#),
    );
    for tag in ["iframe", "object", "embed", "form", "meta", "link", "base"] {
        out = strip_all(
            &out,
            &re(&format!(r"(?is)<{0}[^>]*>.*?</{0}>|<{0}[^>]*/?>", tag)),
        );
    }

    let img_re = re(r#"(?i)<img[^>]+src\s*=\s*["']?([^"'\s>]+)"#);
    let mut remote = Vec::new();

    if block_remote_images {
        out = replace_all(&out, &img_re, |caps| {
            let whole = caps.get(0).map(|m| m.as_str()).unwrap_or("");
            let src = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("//") {
                remote.push(src.to_string());
                format!(
                    "<span class=\"striker-blocked-img\" data-src=\"{}\">[image]</span>",
                    html_escape::encode_double_quoted_attribute(src)
                )
            } else {
                whole.to_string()
            }
        });
    } else {
        for caps in img_re.captures_iter(&out) {
            if let Some(m) = caps.get(1) {
                let src = m.as_str();
                if src.starts_with("http") {
                    remote.push(src.to_string());
                }
            }
        }
    }

    SanitizedHtml {
        html: out,
        remote_urls: remote,
    }
}

/// Extract all http(s) links from an HTML body for display as a clickable list.
pub fn extract_links(html: &str) -> Vec<String> {
    let url_re = re(r#"https?://[^\s"'<>]+"#);
    let mut links: Vec<String> = url_re
        .find_iter(html)
        .map(|m| {
            m.as_str()
                .trim_end_matches(|c: char| ".,;:!?)\"'".contains(c))
                .to_string()
        })
        .collect();
    links.sort();
    links.dedup();
    links
}

/// Check whether a URL is safe to open externally.
pub fn is_safe_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
}

/// Open a URL in the default browser after validation.
pub fn open_url(url: &str) -> crate::utils::Result<()> {
    if !is_safe_url(url) {
        return Err(crate::utils::StrikerError::InvalidInput(
            "refusing to open unsafe URL".into(),
        ));
    }
    webbrowser::open(url).map_err(|e| crate::utils::StrikerError::Other(e.to_string()))
}
