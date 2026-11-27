use roxmltree::{Document, Node, NodeType};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const MAX_SVG_BYTES: usize = 64 * 1024;
const MAX_SVG_NODES: usize = 256;
const MAX_SVG_DEPTH: usize = 8;
const MAX_ATTRIBUTE_BYTES: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SvgElement {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<SvgElement>,
}

#[cfg(test)]
fn pascal_case_to_slug(name: &str) -> Result<String, String> {
    if name.is_empty() || !name.as_bytes()[0].is_ascii_uppercase() {
        return Err("Lucide component names must use PascalCase".into());
    }
    if !name.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return Err("Lucide component names may contain only ASCII letters".into());
    }

    let bytes = name.as_bytes();
    let mut slug = String::with_capacity(name.len() + 8);
    for (index, byte) in bytes.iter().copied().enumerate() {
        if index > 0 {
            let previous = bytes[index - 1];
            let next_is_lowercase = bytes.get(index + 1).is_some_and(u8::is_ascii_lowercase);
            let starts_word = byte.is_ascii_uppercase()
                && (previous.is_ascii_lowercase()
                    || previous.is_ascii_digit()
                    || previous.is_ascii_uppercase() && next_is_lowercase);
            if starts_word {
                slug.push('-');
            }
        }
        slug.push(char::from(byte).to_ascii_lowercase());
    }
    Ok(slug)
}

pub(super) fn parse_lucide_svg(source: &str) -> Result<Vec<SvgElement>, String> {
    if source.len() > MAX_SVG_BYTES {
        return Err("Lucide SVG exceeds the 64 KiB limit".into());
    }
    let normalized = source.to_ascii_lowercase();
    if normalized.contains("<!doctype") || normalized.contains("<!entity") {
        return Err("Lucide SVG must not contain a document type or entity declaration".into());
    }
    let document =
        Document::parse(source).map_err(|_| "Lucide SVG is not valid XML".to_string())?;
    let root = document.root_element();
    if root.tag_name().name() != "svg" || root.tag_name().namespace() != Some(SVG_NAMESPACE) {
        return Err("Lucide asset must have an SVG namespace root element".into());
    }
    if root.attribute("viewBox") != Some("0 0 24 24") {
        return Err("Lucide SVG must use the 24 by 24 viewBox".into());
    }
    for attribute in root.attributes() {
        let name = attribute.name();
        if !matches!(
            name,
            "xmlns"
                | "width"
                | "height"
                | "viewBox"
                | "fill"
                | "stroke"
                | "stroke-width"
                | "stroke-linecap"
                | "stroke-linejoin"
                | "class"
        ) {
            return Err(format!("Lucide SVG root attribute `{name}` is not allowed"));
        }
        validate_attribute_value(attribute.value())?;
    }

    let mut remaining_nodes = MAX_SVG_NODES;
    root.children()
        .filter(|node| !is_whitespace_text(*node))
        .map(|node| parse_svg_node(node, 1, &mut remaining_nodes))
        .collect()
}

fn is_whitespace_text(node: Node<'_, '_>) -> bool {
    node.node_type() == NodeType::Text && node.text().is_some_and(|text| text.trim().is_empty())
}

fn parse_svg_node(
    node: Node<'_, '_>,
    depth: usize,
    remaining_nodes: &mut usize,
) -> Result<SvgElement, String> {
    if node.node_type() != NodeType::Element {
        return Err("Lucide SVG may contain only supported vector elements".into());
    }
    if depth > MAX_SVG_DEPTH || *remaining_nodes == 0 {
        return Err("Lucide SVG exceeds the element nesting or node limit".into());
    }
    *remaining_nodes -= 1;
    let element = node.tag_name().name();
    if !matches!(
        element,
        "path" | "circle" | "ellipse" | "line" | "polyline" | "polygon" | "rect" | "g"
    ) || node.tag_name().namespace() != Some(SVG_NAMESPACE)
    {
        return Err(format!("Lucide SVG element `{element}` is not allowed"));
    }

    let mut attributes = Vec::new();
    for attribute in node.attributes() {
        let name = attribute.name();
        if !attribute_allowed(element, name) {
            return Err(format!(
                "Lucide SVG attribute `{name}` is not allowed on `{element}`"
            ));
        }
        validate_attribute_value(attribute.value())?;
        attributes.push((name.to_string(), attribute.value().to_string()));
    }
    let children = node
        .children()
        .filter(|child| !is_whitespace_text(*child))
        .map(|child| parse_svg_node(child, depth + 1, remaining_nodes))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SvgElement {
        name: element.to_string(),
        attributes,
        children,
    })
}

fn attribute_allowed(element: &str, attribute: &str) -> bool {
    matches!(
        attribute,
        "d" | "cx"
            | "cy"
            | "r"
            | "rx"
            | "ry"
            | "x"
            | "y"
            | "x1"
            | "y1"
            | "x2"
            | "y2"
            | "width"
            | "height"
            | "points"
            | "transform"
            | "fill"
            | "fill-rule"
            | "clip-rule"
            | "stroke"
            | "stroke-width"
            | "stroke-linecap"
            | "stroke-linejoin"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "opacity"
            | "vector-effect"
    ) && match element {
        "path" => {
            attribute == "d"
                || !matches!(
                    attribute,
                    "cx" | "cy" | "r" | "rx" | "ry" | "x1" | "y1" | "x2" | "y2" | "points"
                )
        }
        "circle" => matches!(
            attribute,
            "cx" | "cy"
                | "r"
                | "fill"
                | "stroke"
                | "stroke-width"
                | "stroke-linecap"
                | "stroke-linejoin"
                | "opacity"
        ),
        "ellipse" => matches!(
            attribute,
            "cx" | "cy"
                | "rx"
                | "ry"
                | "fill"
                | "stroke"
                | "stroke-width"
                | "stroke-linecap"
                | "stroke-linejoin"
                | "opacity"
        ),
        "line" => matches!(
            attribute,
            "x1" | "y1"
                | "x2"
                | "y2"
                | "stroke"
                | "stroke-width"
                | "stroke-linecap"
                | "stroke-linejoin"
                | "opacity"
        ),
        "polyline" | "polygon" => matches!(
            attribute,
            "points"
                | "fill"
                | "stroke"
                | "stroke-width"
                | "stroke-linecap"
                | "stroke-linejoin"
                | "opacity"
        ),
        "rect" => matches!(
            attribute,
            "x" | "y"
                | "width"
                | "height"
                | "rx"
                | "ry"
                | "fill"
                | "stroke"
                | "stroke-width"
                | "stroke-linecap"
                | "stroke-linejoin"
                | "opacity"
        ),
        "g" => !matches!(
            attribute,
            "d" | "cx"
                | "cy"
                | "r"
                | "rx"
                | "ry"
                | "x1"
                | "y1"
                | "x2"
                | "y2"
                | "x"
                | "y"
                | "width"
                | "height"
                | "points"
        ),
        _ => false,
    }
}

fn validate_attribute_value(value: &str) -> Result<(), String> {
    if value.len() > MAX_ATTRIBUTE_BYTES
        || value.chars().any(char::is_control)
        || value.to_ascii_lowercase().contains("url(")
        || value.to_ascii_lowercase().contains("javascript:")
    {
        return Err("Lucide SVG contains an unsafe or oversized attribute value".into());
    }
    Ok(())
}

pub(super) fn emit_svg_elements(elements: &[SvgElement]) -> String {
    elements
        .iter()
        .map(emit_svg_element)
        .collect::<Vec<_>>()
        .join(", ")
}

fn emit_svg_element(element: &SvgElement) -> String {
    let attributes = element
        .attributes
        .iter()
        .map(|(name, value)| {
            format!(
                "{}: {}",
                serde_json::to_string(name).expect("attribute names are valid strings"),
                serde_json::to_string(value).expect("attribute values are valid strings")
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let children = emit_svg_elements(&element.children);
    format!(
        "h({}, {{{attributes}}}{children_arg})",
        serde_json::to_string(&element.name).expect("SVG element names are valid strings"),
        children_arg = if children.is_empty() {
            String::new()
        } else {
            format!(", {children}")
        }
    )
}

#[cfg(test)]
mod tests {
    use super::{SVG_NAMESPACE, parse_lucide_svg, pascal_case_to_slug};

    #[test]
    fn pascal_case_names_map_to_official_lucide_slugs() {
        assert_eq!(
            pascal_case_to_slug("SquareArrowLeftEnter").unwrap(),
            "square-arrow-left-enter"
        );
        assert_eq!(pascal_case_to_slug("Minus").unwrap(), "minus");
        assert_eq!(pascal_case_to_slug("Usb").unwrap(), "usb");
        assert!(pascal_case_to_slug("minus").is_err());
        assert!(pascal_case_to_slug("Icon1").is_err());
    }

    #[test]
    fn lucide_svg_parser_accepts_static_vector_paths() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14"/></svg>"#;
        let nodes = parse_lucide_svg(svg).unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].name, "path");
        assert_eq!(nodes[0].attributes[0], ("d".into(), "M5 12h14".into()));
    }

    #[test]
    fn lucide_svg_parser_rejects_active_or_external_content() {
        let event_handler = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M1 1" onload="alert(1)"/></svg>"#;
        let external_link = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M1 1" href="https://attacker.invalid"/></svg>"#;
        let foreign_element =
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><foreignObject/></svg>"#;
        let url_paint = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M1 1" fill="url(https://attacker.invalid)"/></svg>"#;
        assert!(parse_lucide_svg(event_handler).is_err());
        assert!(parse_lucide_svg(external_link).is_err());
        assert!(parse_lucide_svg(foreign_element).is_err());
        assert!(parse_lucide_svg(url_paint).is_err());
    }

    #[test]
    fn lucide_svg_parser_preserves_supported_nested_geometry() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g transform="translate(1 2)"><rect x="2" y="3" width="4" height="5" rx="1"/></g></svg>"#;
        let nodes = parse_lucide_svg(svg).unwrap();
        assert_eq!(nodes[0].name, "g");
        assert_eq!(nodes[0].children[0].name, "rect");
        assert_eq!(
            nodes[0].attributes[0],
            ("transform".into(), "translate(1 2)".into())
        );
    }

    #[test]
    fn lucide_svg_parser_enforces_size_depth_and_root_attribute_limits() {
        let oversized = format!(
            "<svg xmlns=\"{SVG_NAMESPACE}\" viewBox=\"0 0 24 24\">{}</svg>",
            " ".repeat(64 * 1024)
        );
        let mut deeply_nested = format!("<svg xmlns=\"{SVG_NAMESPACE}\" viewBox=\"0 0 24 24\">");
        deeply_nested.push_str(&"<g>".repeat(9));
        deeply_nested.push_str("<path d=\"M1 1\"/>");
        deeply_nested.push_str(&"</g>".repeat(9));
        deeply_nested.push_str("</svg>");
        let unsafe_root = format!(
            "<svg xmlns=\"{SVG_NAMESPACE}\" viewBox=\"0 0 24 24\" onload=\"alert(1)\"><path d=\"M1 1\"/></svg>"
        );
        assert!(parse_lucide_svg(&oversized).is_err());
        assert!(parse_lucide_svg(&deeply_nested).is_err());
        assert!(parse_lucide_svg(&unsafe_root).is_err());
    }
}
