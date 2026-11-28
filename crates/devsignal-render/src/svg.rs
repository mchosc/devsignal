use std::collections::BTreeSet;

use quick_xml::{
    Reader, Writer,
    events::{BytesEnd, BytesStart, BytesText, Event},
};
use unicode_segmentation::UnicodeSegmentation;

use crate::RenderError;

mod activity;
mod panels;
pub use activity::activity_chart;
pub use panels::{banner, panel};

const WIDTH: usize = 960;
pub const SVG_MAX_BYTES: usize = 500 * 1024;
const NAMESPACE: &str = "http://www.w3.org/2000/svg";
const FONT: &str = "system-ui,sans-serif";

struct Canvas {
    writer: Writer<Vec<u8>>,
}

impl Canvas {
    fn new(height: usize, title: &str, desc: &str) -> Result<Self, RenderError> {
        let mut canvas = Self {
            writer: Writer::new(Vec::new()),
        };
        let view = format!("0 0 {WIDTH} {height}");
        let mut root = BytesStart::new("svg");
        for attr in [
            ("xmlns", NAMESPACE),
            ("viewBox", &view),
            ("role", "img"),
            ("aria-labelledby", "svg-title svg-desc"),
        ] {
            root.push_attribute(attr);
        }
        canvas.event(Event::Start(root))?;
        canvas.node("title", &[("id", "svg-title")], Some(title))?;
        canvas.node("desc", &[("id", "svg-desc")], Some(desc))?;
        Ok(canvas)
    }

    fn event(&mut self, event: Event<'_>) -> Result<(), RenderError> {
        self.writer.write_event(event).map_err(|_| RenderError::Svg)
    }

    fn node(
        &mut self,
        name: &str,
        attrs: &[(&str, &str)],
        text: Option<&str>,
    ) -> Result<(), RenderError> {
        let mut node = BytesStart::new(name);
        for attr in attrs {
            node.push_attribute(*attr);
        }
        if let Some(text) = text {
            self.event(Event::Start(node))?;
            self.event(Event::Text(BytesText::new(text)))?;
            self.event(Event::End(BytesEnd::new(name)))
        } else {
            self.event(Event::Empty(node))
        }
    }

    fn rect(
        &mut self,
        [x, y, width, height]: [usize; 4],
        fill: &str,
        border: &str,
        rx: usize,
    ) -> Result<(), RenderError> {
        let [x, y, width, height, rx] = [x, y, width, height, rx].map(|n| n.to_string());
        self.node(
            "rect",
            &[
                ("x", &x),
                ("y", &y),
                ("width", &width),
                ("height", &height),
                ("rx", &rx),
                ("fill", fill),
                ("stroke", border),
            ],
            None,
        )
    }

    fn line(&mut self, [x1, y1, x2, y2]: [usize; 4], color: &str) -> Result<(), RenderError> {
        let [x1, y1, x2, y2] = [x1, y1, x2, y2].map(|n| n.to_string());
        self.node(
            "line",
            &[
                ("x1", &x1),
                ("y1", &y1),
                ("x2", &x2),
                ("y2", &y2),
                ("stroke", color),
            ],
            None,
        )
    }

    fn circle(&mut self, [x, y, radius]: [usize; 3], fill: &str) -> Result<(), RenderError> {
        let [x, y, radius] = [x, y, radius].map(|n| n.to_string());
        self.node(
            "circle",
            &[("cx", &x), ("cy", &y), ("r", &radius), ("fill", fill)],
            None,
        )
    }

    fn text(
        &mut self,
        [x, y]: [usize; 2],
        content: &str,
        size: usize,
        color: &str,
        bold: bool,
    ) -> Result<(), RenderError> {
        let [x, y, size] = [x, y, size].map(|n| n.to_string());
        self.node(
            "text",
            &[
                ("x", &x),
                ("y", &y),
                ("font-family", FONT),
                ("font-size", &size),
                ("fill", color),
                ("font-weight", if bold { "700" } else { "400" }),
            ],
            Some(content),
        )
    }

    fn finish(mut self) -> Result<Vec<u8>, RenderError> {
        self.event(Event::End(BytesEnd::new("svg")))?;
        let data = self.writer.into_inner();
        validate_svg(&data)?;
        Ok(data)
    }
}

fn short(text: &str, limit: usize) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut graphemes = clean.grapheme_indices(true);
    if let Some((position, _)) = graphemes.nth(limit.saturating_sub(1))
        && graphemes.next().is_some()
    {
        return format!("{}…", &clean[..position]);
    }
    clean
}

pub fn validate_svg(bytes: &[u8]) -> Result<(), RenderError> {
    use RenderError::Svg;
    if bytes.len() > SVG_MAX_BYTES {
        return Err(RenderError::Limits);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Svg)?;
    let mut input = Reader::from_str(text);
    let mut stack = Vec::new();
    let (mut root, mut title, mut description) = (false, false, false);
    let (mut title_text, mut description_text) = (false, false);
    loop {
        match input.read_event().map_err(|_| Svg)? {
            Event::Start(tag) => {
                let name = check_tag(&tag)?;
                match (stack.last().copied(), name) {
                    (None, "svg") if !root => root = true,
                    (Some("svg"), "title") if !title => title = true,
                    (Some("svg"), "desc") if !description => description = true,
                    (Some("svg" | "g"), "text" | "g") if stack.len() < 12 => {}
                    _ => return Err(Svg),
                }
                stack.push(name);
            }
            Event::Empty(tag) => {
                if !matches!(stack.last().copied(), Some("svg" | "g"))
                    || !matches!(check_tag(&tag)?, "rect" | "line" | "circle")
                {
                    return Err(Svg);
                }
            }
            Event::End(tag) => {
                if stack.pop() != Some(tag.name().as_ref()) {
                    return Err(Svg);
                }
            }
            Event::Text(text) => {
                let text: &str = text.as_ref();
                if text.contains('&')
                    || text.contains("]]>")
                    || text.chars().any(|ch| {
                        (ch.is_control() && !matches!(ch, '\t' | '\n' | '\r'))
                            || matches!(ch, '\u{fffe}' | '\u{ffff}')
                    })
                {
                    return Err(Svg);
                }
                if text
                    .chars()
                    .all(|ch| matches!(ch, ' ' | '\t' | '\n' | '\r'))
                {
                    continue;
                }
                mark_text(
                    stack.last().copied(),
                    &mut title_text,
                    &mut description_text,
                )?;
            }
            Event::GeneralRef(reference) => {
                if !matches!(reference.as_ref(), "amp" | "lt" | "gt" | "quot" | "apos") {
                    return Err(Svg);
                }
                mark_text(
                    stack.last().copied(),
                    &mut title_text,
                    &mut description_text,
                )?;
            }
            Event::Eof
                if root
                    && title
                    && description
                    && title_text
                    && description_text
                    && stack.is_empty() =>
            {
                return Ok(());
            }
            _ => return Err(Svg),
        }
    }
}

fn mark_text(tag: Option<&str>, title: &mut bool, desc: &mut bool) -> Result<(), RenderError> {
    match tag {
        Some("title") => *title = true,
        Some("desc") => *desc = true,
        Some("text") => {}
        _ => return Err(RenderError::Svg),
    }
    Ok(())
}

fn check_tag(tag: &BytesStart<'_>) -> Result<&'static str, RenderError> {
    use RenderError::Svg;
    let (name, required, optional): (&str, &[&str], &[&str]) = match tag.name().as_ref() {
        "svg" => ("svg", &["xmlns", "viewBox", "role", "aria-labelledby"], &[]),
        "title" => ("title", &["id"], &[]),
        "desc" => ("desc", &["id"], &[]),
        "g" => ("g", &[], &[]),
        "rect" => (
            "rect",
            &["x", "y", "width", "height", "fill"],
            &["rx", "stroke"],
        ),
        "line" => ("line", &["x1", "y1", "x2", "y2", "stroke"], &[]),
        "circle" => ("circle", &["cx", "cy", "r", "fill"], &[]),
        "text" => (
            "text",
            &["x", "y", "font-family", "font-size", "fill"],
            &["font-weight"],
        ),
        _ => return Err(Svg),
    };
    let mut seen = BTreeSet::new();
    for attr in tag.attributes() {
        let attr = attr.map_err(|_| Svg)?;
        let key = attr.key.as_ref();
        if !(required.contains(&key) || optional.contains(&key))
            || !seen.insert(attr.key.0)
            || !check_attr(name, key, &attr.value)
        {
            return Err(Svg);
        }
    }
    if !required.iter().all(|key| seen.contains(key)) {
        return Err(Svg);
    }
    Ok(name)
}

fn check_attr(tag: &str, key: &str, value: &str) -> bool {
    let number = |value: &str| {
        if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        value.parse::<usize>().ok()
    };
    match key {
        "xmlns" => value == NAMESPACE,
        "viewBox" => {
            let parts = value.split(' ').collect::<Vec<_>>();
            matches!(&parts[..], ["0", "0", w, h] if number(w) == Some(WIDTH) && number(h).is_some_and(|h| (1..=2048).contains(&h)))
        }
        "id" => matches!((tag, value), ("title", "svg-title") | ("desc", "svg-desc")),
        "role" => value == "img",
        "aria-labelledby" => value == "svg-title svg-desc",
        "fill" | "stroke" => {
            value == "none"
                || value
                    .strip_prefix('#')
                    .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        }
        "font-family" => value == FONT,
        "font-size" => number(value).is_some_and(|size| (8..=114).contains(&size)),
        "font-weight" => matches!(value, "400" | "700"),
        _ => number(value).is_some_and(|size| size <= 2048),
    }
}
