use crate::{
    modules::{Row, View},
    theme::Variant,
};

const STYLE: &str = r#"
:root{color-scheme:light dark;--bg:#F5F8FC;--panel:#FFF;--text:#132238;--sub:#475569;--edge:#CBD5E1;--accent:#075985}
@media(prefers-color-scheme:dark){:root{--bg:#080E19;--panel:#101D2E;--text:#EDF5FF;--sub:#B0C1D5;--edge:#28435C;--accent:#63CFFF}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:16px/1.55 system-ui,sans-serif;overflow-wrap:anywhere}
.frame{max-width:1016px;margin:auto;padding:0 28px 48px}.top{display:flex;justify-content:space-between;gap:12px;align-items:center;padding:22px 0;border-bottom:1px solid var(--edge);font:700 13px ui-monospace,monospace;letter-spacing:.045em;color:var(--accent)}
.badge{border:1px solid var(--edge);border-radius:20px;padding:5px 10px;text-align:center}.hero{padding:28px 0 12px}h1,h2,h3,p{margin:0}h1{font-size:clamp(30px,5vw,52px);line-height:1.12}h2{font-size:clamp(22px,3vw,28px);line-height:1.2}h3{font-size:16px}
.kicker{color:var(--accent);font:700 13px ui-monospace,monospace;margin:4px 0 12px}.headline{font-size:clamp(17px,3vw,21px);margin:8px 0 12px}.muted,.note{color:var(--sub)}p+p{margin-top:8px}.section{padding:24px;background:var(--panel);border:1px solid var(--edge);border-radius:14px;margin-top:18px}.section h2{margin-bottom:8px}
picture,img{display:block}img{width:100%;height:auto;border-radius:12px}.hero picture,.section picture{margin-top:16px}.rows{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,260px),1fr));gap:10px;margin-top:16px;padding:0;list-style:none}.row{border:1px solid var(--edge);border-radius:10px;padding:12px 14px}.row .note{font-size:.86rem;margin-bottom:2px}.row p:last-child{margin-top:3px}
a{color:var(--accent);text-underline-offset:.18em}a:focus-visible{outline:2px solid var(--accent);outline-offset:3px}.skip{position:absolute;left:-9999px}.skip:focus{left:12px;top:8px;padding:8px;background:var(--panel);z-index:1}footer{margin-top:24px;color:var(--sub);font-size:.9rem}
@media(max-width:580px){.frame{padding:0 12px 28px}.section{padding:16px}.top{padding:14px 0;font-size:11px}.hero{padding-top:20px}}
"#;

pub fn document(view: &View<'_>, pictures: &[Variant]) -> String {
    let mut out = String::from(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src 'self' file:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\"><title>DevSignal — Synthetic Command Centre demo</title><style>",
    );
    out.push_str(STYLE);
    out.push_str("</style></head><body><a class=\"skip\" href=\"#main\">Skip to content</a><div class=\"frame\"><header class=\"top\"><span>DEV SIGNAL / COMMAND CENTRE</span><span class=\"badge\">SYNTHETIC DEMO</span></header><main id=\"main\"><section class=\"hero\" aria-labelledby=\"identity\">");
    out.push_str(&format!("<p class=\"kicker\">OFFLINE PORTFOLIO</p><h1 id=\"identity\">{}</h1><p class=\"muted\">@{}</p><p class=\"headline\">{}</p><p class=\"muted\">Synthetic demo. All projects, affiliations and activity shown here are fixture data.</p>", escape(view.name), escape(view.login), escape(view.headline)));
    if view.banner {
        out.push_str(&picture(
            "../assets/devsignal",
            "banner",
            "Command Centre identity banner for the synthetic developer",
            pictures,
        ));
    }
    for value in [view.biography, view.philosophy].into_iter().flatten() {
        out.push_str(&format!("<p>{}</p>", escape(value)));
    }
    rows(&mut out, &view.links);
    out.push_str("</section>");
    for section in &view.sections {
        out.push_str(&format!("<section class=\"section\" aria-labelledby=\"section-{}\"><h2 id=\"section-{}\">{}</h2><p class=\"muted\">{}</p>", section.id, section.id, escape(section.title), escape(&section.note)));
        if section.content.has_graphic() {
            out.push_str(&picture(
                "../assets/devsignal",
                section.id,
                section.title,
                pictures,
            ));
        }
        let empty = section.content.empty_text();
        if !empty.is_empty() {
            out.push_str(&format!("<p>{}</p>", escape(empty)));
        }
        rows(&mut out, &section.content.rows());
        out.push_str("</section>");
    }
    out.push_str("</main><footer>Generated locally by DevSignal. Preview uses bundled assets; no analytics or external rendering.</footer></div></body></html>\n");
    out
}

fn rows(out: &mut String, rows: &[Row]) {
    if rows.is_empty() {
        return;
    }
    out.push_str("<ul class=\"rows\">");
    for row in rows {
        let title = escape(&row.title);
        let linked = if let Some(url) = &row.href {
            format!("<a href=\"{}\">{title}</a>", escape(url))
        } else {
            title
        };
        out.push_str(&format!("<li class=\"row\"><h3>{linked}</h3>"));
        if !row.note.is_empty() {
            out.push_str(&format!("<p class=\"note\">{}</p>", escape(&row.note)));
        }
        if !row.detail.is_empty() {
            out.push_str(&format!("<p>{}</p>", escape(&row.detail)));
        }
        out.push_str("</li>");
    }
    out.push_str("</ul>");
}

pub fn picture(prefix: &str, stem: &str, alt: &str, variants: &[Variant]) -> String {
    let Some(default) = variants.first() else {
        return String::new();
    };
    let mut picture = String::from("<picture>\n");
    if variants.len() > 1 {
        picture.push_str(&format!("  <source media=\"(prefers-color-scheme: dark)\" srcset=\"{prefix}/{stem}-dark.svg\">\n"));
    }
    picture.push_str(&format!(
        "  <img alt=\"{}\" src=\"{prefix}/{stem}-{}.svg\" width=\"960\">\n</picture>\n",
        escape(alt),
        default.name()
    ));
    picture
}

pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            ch if ch.is_control() => out.push(' '),
            ch => out.push(ch),
        }
    }
    out
}
