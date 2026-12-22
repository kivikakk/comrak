use comrak_www::DOC_HEAD;

const HEADER: &str = include_str!("../header.html");
const FOOTER: &str = include_str!("../footer.html");

fn tags(html: &str) -> Vec<&str> {
    html.split('<')
        .skip(1)
        .map(|rest| rest.split_once('>').unwrap().0)
        .collect()
}

fn name(tag: &str) -> &str {
    tag.split_whitespace().next().unwrap()
}

#[test]
fn csp_precedes_everything_it_governs() {
    let tags = tags(HEADER);
    let csp = tags
        .iter()
        .position(|tag| tag.contains(r#"http-equiv="Content-Security-Policy""#))
        .unwrap();
    for tag in &tags[..csp] {
        assert!(
            ["!doctype", "html", "head", "meta"].contains(&name(tag)),
            "<{tag}> precedes the CSP"
        );
    }
}

#[test]
fn own_markup_has_no_inline_script() {
    for html in [HEADER, FOOTER, DOC_HEAD] {
        for tag in tags(html) {
            if name(tag) == "script" {
                assert!(tag.contains(r#" src="/"#), "<{tag}> is inline");
            }
            assert!(
                !tag.split_whitespace()
                    .any(|word| word.starts_with("on") && word.contains('=')),
                "<{tag}> has an event handler"
            );
        }
    }
}
