use devsignal_render::validate_svg;

const DOCUMENT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 250" role="img" aria-labelledby="svg-title svg-desc"><title id="svg-title">Test &amp; check</title><desc id="svg-desc">Synthetic test image</desc><rect x="0" y="0" width="960" height="250" fill="#101D2E"/></svg>"##;

#[test]
fn accepts_one_self_contained_well_formed_document() {
    assert!(validate_svg(DOCUMENT.as_bytes()).is_ok());
}

#[test]
fn rejects_injections_and_structural_violations() {
    for bad in [
        format!("<!DOCTYPE svg>{DOCUMENT}"),
        DOCUMENT.replace("<rect", "<foreignObject"),
        DOCUMENT.replace("<rect", "<rect onload=\"x\""),
        DOCUMENT.replace("<rect", "<rect href=\"https://example.com/image\""),
        DOCUMENT.replace("#101D2E", "url(https://example.com/paint)"),
        DOCUMENT.replace("#101D2E", "#123"),
        DOCUMENT.replace("<rect", "<rect x=\"0\""),
        DOCUMENT.replace("width=\"960\"", "width=\"65535\""),
        DOCUMENT.replace("<rect", "<image"),
        DOCUMENT.replace("&amp;", "&raw;"),
        DOCUMENT.replace("&amp;", "&"),
        DOCUMENT.replace("</desc>", "</text>"),
        DOCUMENT.replace("id=\"svg-title\"", "id=\"other\""),
        DOCUMENT.replace("<title", "<title display=\"none\""),
        format!("{DOCUMENT}{DOCUMENT}"),
        format!("text{DOCUMENT}"),
    ] {
        assert!(validate_svg(bad.as_bytes()).is_err(), "accepted {bad}");
    }
}
