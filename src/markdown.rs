//! Renders AI Markdown to HTML for the web view. Model output is untrusted, so raw HTML is shown as text and
//! links and images are reduced to their label.

use pulldown_cmark::{html, Event, Options, Parser, Tag, TagEnd};

pub fn to_html(markdown: &str) -> String {
    let options = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    let events = Parser::new_ext(markdown, options).filter_map(|event| match event {
        Event::Html(raw) | Event::InlineHtml(raw) => Some(Event::Text(raw)),
        Event::Start(Tag::Link { .. } | Tag::Image { .. }) => None,
        Event::End(TagEnd::Link | TagEnd::Image) => None,
        other => Some(other),
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out
}

#[cfg(test)]
mod tests {
    use super::to_html;

    #[test]
    fn renders_what_summaries_use() {
        let html = to_html("## Decisions\n\n- **Ana**: ship it\n- [ ] Call back\n\n| a | b |\n|---|---|\n| 1 | 2 |\n");
        for part in ["<h2>Decisions</h2>", "<strong>Ana</strong>", "type=\"checkbox\"", "<td>1</td>"] {
            assert!(html.contains(part), "{part} missing in {html}");
        }
    }

    #[test]
    fn model_output_cannot_inject_html() {
        let html = to_html("<script>x()</script>\n\nhi <img src=x onerror=y()> [go](javascript:z()) ![p](http://t/x.png)");
        assert!(!html.contains("<script") && !html.contains("<img") && !html.contains("href"), "{html}");
        assert!(html.contains("go"));
    }
}
