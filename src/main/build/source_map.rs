use serde_json::json;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mapping {
    pub generated_line: usize,
    pub generated_column: usize,
    pub source: String,
    pub source_line: usize,
    pub source_column: usize,
}

pub(super) fn source_position(source: &str, offset: usize) -> (usize, usize) {
    let mut end = offset.min(source.len());
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    let prefix = &source[..end];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count();
    let column = prefix
        .rsplit('\n')
        .next()
        .map_or(0, |line| line.encode_utf16().count());
    (line, column)
}

pub(super) fn build(file: &str, root: &Path, mappings: &[Mapping]) -> Option<String> {
    if mappings.is_empty() {
        return None;
    }
    let sources = mappings
        .iter()
        .map(|mapping| mapping.source.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let source_indices = sources
        .iter()
        .enumerate()
        .map(|(index, source)| (source.as_str(), index))
        .collect::<std::collections::HashMap<_, _>>();
    let mut ordered = mappings.to_vec();
    ordered.sort_by(|left, right| {
        left.generated_line
            .cmp(&right.generated_line)
            .then_with(|| left.generated_column.cmp(&right.generated_column))
    });
    let mut mapping_lines = Vec::<Vec<String>>::new();
    let mut generated_column = 0isize;
    let mut previous_source = 0isize;
    let mut previous_source_line = 0isize;
    let mut previous_source_column = 0isize;
    let mut current_line = 0usize;
    for mapping in &ordered {
        while current_line <= mapping.generated_line {
            mapping_lines.push(Vec::new());
            current_line += 1;
            generated_column = 0;
        }
        let source_index = *source_indices.get(mapping.source.as_str())? as isize;
        let values = [
            mapping.generated_column as isize - generated_column,
            source_index - previous_source,
            mapping.source_line as isize - previous_source_line,
            mapping.source_column as isize - previous_source_column,
        ];
        mapping_lines[mapping.generated_line]
            .push(values.into_iter().map(encode_vlq).collect::<String>());
        generated_column = mapping.generated_column as isize;
        previous_source = source_index;
        previous_source_line = mapping.source_line as isize;
        previous_source_column = mapping.source_column as isize;
    }
    let sources_content = sources
        .iter()
        .map(|source| std::fs::read_to_string(root.join(source)).ok())
        .collect::<Vec<_>>();
    let extended = ordered
        .iter()
        .map(|mapping| {
            json!({
                "generatedLine": mapping.generated_line,
                "generatedColumn": mapping.generated_column,
                "source": mapping.source,
                "sourceLine": mapping.source_line,
                "sourceColumn": mapping.source_column
            })
        })
        .collect::<Vec<_>>();
    serde_json::to_string(&json!({
        "version": 3,
        "file": file,
        "sources": sources,
        "sourcesContent": sources_content,
        "names": [],
        "mappings": mapping_lines.into_iter().map(|line| line.join(",")).collect::<Vec<_>>().join(";"),
        "x_tyrusMappings": extended
    }))
    .ok()
}

fn encode_vlq(value: isize) -> String {
    const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut value = if value < 0 {
        ((-value) as usize) * 2 + 1
    } else {
        (value as usize) * 2
    };
    let mut encoded = String::new();
    loop {
        let mut digit = value & 31;
        value >>= 5;
        if value > 0 {
            digit |= 32;
        }
        encoded.push(BASE64[digit] as char);
        if value == 0 {
            break;
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::{Mapping, build, source_position};
    use std::fs;

    #[test]
    fn source_maps_encode_statement_positions_and_embed_sources() {
        let root = std::env::temp_dir().join(format!("tyrus-source-map-{}", std::process::id()));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/main.tyr"),
            "const answer = 42;\nprint(answer);\n",
        )
        .unwrap();
        let (source_line, source_column) =
            source_position("const answer = 42;\nprint(answer);", 19);
        let map = build(
            "app.js",
            &root,
            &[Mapping {
                generated_line: 12,
                generated_column: 0,
                source: "src/main.tyr".to_string(),
                source_line,
                source_column,
            }],
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_str(&map).unwrap();
        assert_eq!(value["version"], 3);
        assert_eq!(value["sources"][0], "src/main.tyr");
        assert_eq!(
            value["sourcesContent"][0],
            "const answer = 42;\nprint(answer);\n"
        );
        assert_eq!(value["x_tyrusMappings"][0]["sourceLine"], 1);
        assert!(!value["mappings"].as_str().unwrap().is_empty());
        assert_eq!(source_position("a😀\nx", 5), (0, 3));
        fs::remove_dir_all(root).unwrap();
    }
}
