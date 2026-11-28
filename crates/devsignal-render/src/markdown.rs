use crate::{
    html::{escape, picture},
    modules::{Row, View},
    theme::Variant,
};

pub fn document(view: &View<'_>, variants: &[Variant]) -> String {
    let mut out = format!(
        "<!-- Generated locally by DevSignal; synthetic demo, not a live profile. -->\n# {}\n\n> **Synthetic demo:** All projects, affiliations and activity are fixture data.\n\n**{}** · {}\n\n",
        plain(view.name),
        plain(view.login),
        plain(view.headline)
    );
    if view.banner {
        out.push_str(&picture(
            "./assets/devsignal",
            "banner",
            "Command Centre identity banner for the synthetic developer",
            variants,
        ));
        out.push('\n');
    }
    if view.biography.is_some() || view.philosophy.is_some() {
        out.push_str("## About\n\n");
        for text in [view.biography, view.philosophy].into_iter().flatten() {
            out.push_str(&format!("{}\n\n", plain(text)));
        }
    }
    for section in &view.sections {
        out.push_str(&format!(
            "## {}\n\n{}\n\n",
            plain(section.title),
            plain(&section.note)
        ));
        if section.content.has_graphic() {
            let block = picture("./assets/devsignal", section.id, section.title, variants);
            if !block.is_empty() {
                out.push_str(&block);
                out.push('\n');
            }
        }
        let empty = section.content.empty_text();
        if !empty.is_empty() {
            out.push_str(&format!("{}\n\n", plain(empty)));
        }
        rows(&mut out, &section.content.rows());
    }
    if !view.links.is_empty() {
        out.push_str("## Links\n\n");
        rows(&mut out, &view.links);
    }
    out
}

fn rows(out: &mut String, rows: &[Row]) {
    for row in rows {
        let title = plain(&row.title);
        let title = if let Some(url) = &row.href {
            format!("[{title}](<{}>)", escape(url))
        } else {
            title
        };
        out.push_str(&format!("- **{title}**"));
        if !row.note.is_empty() {
            out.push_str(&format!(" · {}", plain(&row.note)));
        }
        if !row.detail.is_empty() {
            out.push_str(&format!(" — {}", plain(&row.detail)));
        }
        out.push('\n');
    }
    if !rows.is_empty() {
        out.push('\n');
    }
}

fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            // Prevent profile mentions and stop punctuation from forming autolinks or markup.
            '@' => out.push_str("&#64;&#8203;"),
            ch if ch.is_ascii_punctuation() => out.push_str(&format!("&#{};", u32::from(ch))),
            ch if ch.is_control() => out.push(' '),
            ch => out.push(ch),
        }
    }
    out
}
