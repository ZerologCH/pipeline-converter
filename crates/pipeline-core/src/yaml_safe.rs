use std::collections::HashMap;
use thiserror::Error;
use yaml_rust2::{Yaml, YamlLoader};

pub const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024; // 2 MiB
pub const MAX_NESTING_DEPTH: usize = 64;
pub const MAX_ANCHORS: usize = 64;
pub const MAX_ALIASES: usize = 64;
pub const MAX_EXPANSION_FACTOR: u64 = 4096;
pub const MAX_AST_NODES: usize = 50_000;

#[derive(Debug, Error)]
pub enum SafeYamlError {
    #[error("Input exceeds maximum allowed size of 2 MiB ({actual} bytes)")]
    Oversize { actual: usize },

    #[error("Invalid filename (path traversal or unsafe characters detected): {filename}")]
    PathTraversal { filename: String },

    #[error("Empty YAML input")]
    EmptyInput,

    #[error("YAML input contains NUL byte")]
    NulByte,

    #[error("YAML anchor/alias bomb protection triggered: {reason}")]
    AliasBomb { reason: String, line: Option<usize> },

    #[error("YAML nesting depth exceeds maximum allowed limit of {MAX_NESTING_DEPTH}")]
    MaxDepthExceeded { line: Option<usize> },

    #[error("YAML document exceeds maximum allowed node count of {MAX_AST_NODES}")]
    MaxNodesExceeded,

    #[error("YAML syntax error: {message}")]
    ParseError { message: String, line: Option<usize> },
}

impl SafeYamlError {
    pub fn code(&self) -> &'static str {
        match self {
            SafeYamlError::Oversize { .. } => "PL-SEC-OVERSIZE",
            SafeYamlError::PathTraversal { .. } => "PL-SEC-PATH-TRAVERSAL",
            SafeYamlError::EmptyInput => "PL-PARSE-EMPTY",
            SafeYamlError::NulByte => "PL-SEC-NUL-BYTE",
            SafeYamlError::AliasBomb { .. } => "PL-SEC-YAML-ALIAS-BOMB",
            SafeYamlError::MaxDepthExceeded { .. } => "PL-SEC-MAX-DEPTH",
            SafeYamlError::MaxNodesExceeded => "PL-SEC-YAML-ALIAS-BOMB",
            SafeYamlError::ParseError { .. } => "PL-PARSE-YAML",
        }
    }

    pub fn line(&self) -> Option<usize> {
        match self {
            SafeYamlError::AliasBomb { line, .. }
            | SafeYamlError::MaxDepthExceeded { line }
            | SafeYamlError::ParseError { line, .. } => *line,
            _ => None,
        }
    }
}

/// Validate optional filename against path traversal and unsafe characters.
pub fn validate_filename(filename: &str) -> Result<(), SafeYamlError> {
    if filename.is_empty() {
        return Ok(());
    }
    if filename.contains('\0')
        || filename.starts_with('/')
        || filename.starts_with('\\')
        || filename.chars().any(|c| c.is_control())
    {
        return Err(SafeYamlError::PathTraversal {
            filename: filename.to_string(),
        });
    }
    // Check Windows drive prefix like C: or C:\
    let bytes = filename.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(SafeYamlError::PathTraversal {
            filename: filename.to_string(),
        });
    }
    for segment in filename.split(['/', '\\']) {
        if segment == ".." {
            return Err(SafeYamlError::PathTraversal {
                filename: filename.to_string(),
            });
        }
    }
    Ok(())
}

/// Strip YAML comments outside single/double quotes on a single line.
fn strip_yaml_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    let mut prev_backslash = false;
    let mut prev_space = true;
    for (idx, ch) in line.char_indices() {
        if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else if in_double {
            if ch == '"' && !prev_backslash {
                in_double = false;
            }
            prev_backslash = ch == '\\' && !prev_backslash;
        } else {
            match ch {
                '\'' => in_single = true,
                '"' => {
                    in_double = true;
                    prev_backslash = false;
                }
                '#' if prev_space => return &line[..idx],
                _ => {}
            }
        }
        prev_space = ch.is_ascii_whitespace() || ch == '[' || ch == '{' || ch == ',';
    }
    line
}

fn is_anchor_char(c: char) -> bool {
    !c.is_whitespace() && !matches!(c, '[' | ']' | '{' | '}' | ',' | ':' | '#')
}

/// Extract `&anchor` and `*alias` tokens from a single uncommented YAML line outside quotes.
fn extract_anchors_and_aliases(line: &str) -> (Vec<String>, Vec<String>) {
    let mut anchors = Vec::new();
    let mut aliases = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;
    let mut prev_bs = false;

    while i < len {
        let ch = chars[i];
        if in_single {
            if ch == '\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if ch == '"' && !prev_bs {
                in_double = false;
            }
            prev_bs = ch == '\\' && !prev_bs;
            i += 1;
            continue;
        }
        match ch {
            '\'' => {
                in_single = true;
                i += 1;
            }
            '"' => {
                in_double = true;
                prev_bs = false;
                i += 1;
            }
            '&' | '*' => {
                let prev_ok = i == 0
                    || chars[i - 1].is_whitespace()
                    || matches!(chars[i - 1], '[' | '{' | ',' | ':' | '-');
                if prev_ok && i + 1 < len && is_anchor_char(chars[i + 1]) {
                    let start = i + 1;
                    let mut end = start;
                    while end < len && is_anchor_char(chars[end]) {
                        end += 1;
                    }
                    let name: String = chars[start..end].iter().collect();
                    if ch == '&' {
                        anchors.push(name);
                    } else {
                        aliases.push(name);
                    }
                    i = end;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    (anchors, aliases)
}

/// Pre-scan raw YAML before parsing to stop anchor/alias bombs and pathological flow nesting.
fn prescan_yaml(input: &str) -> Result<(), SafeYamlError> {
    let mut anchor_count: usize = 0;
    let mut alias_count: usize = 0;
    let mut anchor_weights: HashMap<String, u64> = HashMap::new();
    // Active anchor scopes: (indent_level, anchor_name)
    let mut active_anchors: Vec<(usize, String)> = Vec::new();
    let mut total_expanded_estimate: u64 = 0;

    // Block scalar tracking: Some(header_indent)
    let mut block_scalar_indent: Option<usize> = None;

    // Flow nesting depth tracking across lines
    let mut flow_depth: usize = 0;

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed_start = raw_line.trim_start_matches(' ');
        let indent = raw_line.len() - trimmed_start.len();

        // Skip blank lines
        if trimmed_start.trim().is_empty() {
            continue;
        }

        // If inside a block scalar, stay inside while indented deeper than header
        if let Some(bs_indent) = block_scalar_indent {
            if indent > bs_indent {
                continue;
            } else {
                block_scalar_indent = None;
            }
        }

        let code_part = strip_yaml_comment(raw_line);
        let trimmed = code_part.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Close active anchor scopes whose indent is >= current indent
        while let Some((anc_indent, _)) = active_anchors.last() {
            if indent <= *anc_indent {
                active_anchors.pop();
            } else {
                break;
            }
        }

        // Check flow bracket nesting depth
        let mut in_single = false;
        let mut in_double = false;
        let mut prev_bs = false;
        for ch in code_part.chars() {
            if in_single {
                if ch == '\'' {
                    in_single = false;
                }
                continue;
            }
            if in_double {
                if ch == '"' && !prev_bs {
                    in_double = false;
                }
                prev_bs = ch == '\\' && !prev_bs;
                continue;
            }
            match ch {
                '\'' => in_single = true,
                '"' => {
                    in_double = true;
                    prev_bs = false;
                }
                '[' | '{' => {
                    flow_depth += 1;
                    if flow_depth > MAX_NESTING_DEPTH {
                        return Err(SafeYamlError::MaxDepthExceeded {
                            line: Some(line_no),
                        });
                    }
                }
                ']' | '}' => {
                    flow_depth = flow_depth.saturating_sub(1);
                }
                _ => {}
            }
        }

        // Extract anchors & aliases on this line
        let (line_anchors, line_aliases) = extract_anchors_and_aliases(code_part);

        // First compute weight added by any aliases on this line
        let mut line_alias_weight: u64 = 0;
        for al in &line_aliases {
            alias_count += 1;
            if alias_count > MAX_ALIASES {
                return Err(SafeYamlError::AliasBomb {
                    reason: format!(
                        "Alias count {} exceeds maximum allowed limit of {}",
                        alias_count, MAX_ALIASES
                    ),
                    line: Some(line_no),
                });
            }
            let w = anchor_weights.get(al).copied().unwrap_or(2);
            line_alias_weight = line_alias_weight.saturating_add(w);
            total_expanded_estimate = total_expanded_estimate.saturating_add(w);
            if total_expanded_estimate > MAX_EXPANSION_FACTOR {
                return Err(SafeYamlError::AliasBomb {
                    reason: format!(
                        "Estimated alias expansion ({}) exceeds safe limit of {}",
                        total_expanded_estimate, MAX_EXPANSION_FACTOR
                    ),
                    line: Some(line_no),
                });
            }
        }

        // Attribute alias weight to any enclosing anchor scopes
        if line_alias_weight > 0 {
            for (_, anc_name) in &active_anchors {
                let entry = anchor_weights.entry(anc_name.clone()).or_insert(1);
                *entry = entry.saturating_add(line_alias_weight);
                if *entry > MAX_EXPANSION_FACTOR {
                    return Err(SafeYamlError::AliasBomb {
                        reason: format!(
                            "Anchor '&{}' expansion weight ({}) exceeds safe limit of {}",
                            anc_name, *entry, MAX_EXPANSION_FACTOR
                        ),
                        line: Some(line_no),
                    });
                }
            }
        }

        // Register anchors defined on this line
        for anc in line_anchors {
            anchor_count += 1;
            if anchor_count > MAX_ANCHORS {
                return Err(SafeYamlError::AliasBomb {
                    reason: format!(
                        "Anchor count {} exceeds maximum allowed limit of {}",
                        anchor_count, MAX_ANCHORS
                    ),
                    line: Some(line_no),
                });
            }
            let initial_weight = 1u64.saturating_add(line_alias_weight).max(2);
            if initial_weight > MAX_EXPANSION_FACTOR {
                return Err(SafeYamlError::AliasBomb {
                    reason: format!(
                        "Anchor '&{}' expansion weight ({}) exceeds safe limit of {}",
                        anc, initial_weight, MAX_EXPANSION_FACTOR
                    ),
                    line: Some(line_no),
                });
            }
            anchor_weights.insert(anc.clone(), initial_weight);
            active_anchors.push((indent, anc));
        }

        // Detect start of block scalar (`|` or `>` at end of line)
        let ends_with_block_scalar = trimmed.ends_with('|')
            || trimmed.ends_with("|-")
            || trimmed.ends_with("|+")
            || trimmed.ends_with('>')
            || trimmed.ends_with(">-")
            || trimmed.ends_with(">+");
        if ends_with_block_scalar {
            // Confirm it follows `:` or `- ` or start of value
            let before = trimmed.trim_end_matches(['|', '>', '-', '+']).trim_end();
            if before.ends_with(':') || before == "-" || before.ends_with("- ") {
                block_scalar_indent = Some(indent);
            }
        }
    }

    Ok(())
}

/// Verify parsed AST nesting depth and total node budget.
fn check_ast_limits(node: &Yaml, depth: usize, nodes: &mut usize) -> Result<(), SafeYamlError> {
    if depth > MAX_NESTING_DEPTH {
        return Err(SafeYamlError::MaxDepthExceeded { line: None });
    }
    *nodes += 1;
    if *nodes > MAX_AST_NODES {
        return Err(SafeYamlError::MaxNodesExceeded);
    }
    match node {
        Yaml::Array(arr) => {
            for item in arr {
                check_ast_limits(item, depth + 1, nodes)?;
            }
        }
        Yaml::Hash(map) => {
            for (k, v) in map {
                check_ast_limits(k, depth + 1, nodes)?;
                check_ast_limits(v, depth + 1, nodes)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Expand YAML merge keys (`<<: *anchor` or `<<: [*a, *b]`) recursively.
fn expand_merge_keys(node: Yaml, depth: usize) -> Result<Yaml, SafeYamlError> {
    if depth > MAX_NESTING_DEPTH {
        return Err(SafeYamlError::MaxDepthExceeded { line: None });
    }
    match node {
        Yaml::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(expand_merge_keys(item, depth + 1)?);
            }
            Ok(Yaml::Array(out))
        }
        Yaml::Hash(map) => {
            let mut merged = yaml_rust2::yaml::Hash::new();
            let mut deferred_entries: Vec<(Yaml, Yaml)> = Vec::new();
            for (k, v) in map {
                let expanded_v = expand_merge_keys(v, depth + 1)?;
                if k.as_str() == Some("<<") {
                    match expanded_v {
                        Yaml::Hash(src) => {
                            for (sk, sv) in src {
                                merged.entry(sk).or_insert(sv);
                            }
                        }
                        Yaml::Array(items) => {
                            for item in items {
                                if let Yaml::Hash(src) = item {
                                    for (sk, sv) in src {
                                        merged.entry(sk).or_insert(sv);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                } else {
                    deferred_entries.push((k, expanded_v));
                }
            }
            // Explicit keys override merged keys
            for (k, v) in deferred_entries {
                merged.insert(k, v);
            }
            Ok(Yaml::Hash(merged))
        }
        other => Ok(other),
    }
}

/// Lightweight source line lookup built from raw YAML text.
#[derive(Debug, Default, Clone)]
pub struct LineIndex {
    lines: Vec<String>,
}

impl LineIndex {
    pub fn new(input: &str) -> Self {
        Self {
            lines: input.lines().map(|l| l.to_string()).collect(),
        }
    }

    /// Find 1-indexed line number for a key name (optionally after a given start line).
    pub fn find_key(&self, key: &str, after_line: usize) -> Option<usize> {
        let needle_plain = format!("{}:", key);
        let needle_single = format!("'{}':", key);
        let needle_double = format!("\"{}\":", key);
        let start = after_line.saturating_sub(1);
        for (idx, line) in self.lines.iter().enumerate().skip(start) {
            let trimmed = line.trim_start();
            if trimmed.starts_with('#') {
                continue;
            }
            let after_dash = trimmed.strip_prefix("- ").unwrap_or(trimmed).trim_start();
            if after_dash.starts_with(&needle_plain)
                || after_dash.starts_with(&needle_single)
                || after_dash.starts_with(&needle_double)
            {
                return Some(idx + 1);
            }
        }
        None
    }

    /// Find 1-indexed line number containing a substring.
    pub fn find_substring(&self, needle: &str, after_line: usize) -> Option<usize> {
        if needle.is_empty() {
            return None;
        }
        let start = after_line.saturating_sub(1);
        for (idx, line) in self.lines.iter().enumerate().skip(start) {
            if line.contains(needle) {
                return Some(idx + 1);
            }
        }
        None
    }
}

#[derive(Debug)]
pub struct ParsedYaml {
    pub doc: Yaml,
    pub docs: Vec<Yaml>,
    pub line_index: LineIndex,
}

/// Validate raw non-YAML pipeline input (e.g. Jenkinsfile) for path traversal, size,
/// NUL bytes, empty content, and brace/bracket nesting depth outside quotes and comments.
pub fn validate_raw_input_limits(
    input: &str,
    filename: Option<&str>,
) -> Result<LineIndex, SafeYamlError> {
    if let Some(name) = filename {
        validate_filename(name)?;
    }
    if input.len() > MAX_INPUT_BYTES {
        return Err(SafeYamlError::Oversize {
            actual: input.len(),
        });
    }
    if input.contains('\0') {
        return Err(SafeYamlError::NulByte);
    }
    if input.trim().is_empty() {
        return Err(SafeYamlError::EmptyInput);
    }

    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut line_no = 1usize;
    let mut depth = 0usize;

    while i < len {
        let b = bytes[i];
        if b == b'\n' {
            line_no += 1;
            i += 1;
            continue;
        }
        // Line comment: // ...
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment: /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            while i < len {
                if bytes[i] == b'\n' {
                    line_no += 1;
                }
                if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            continue;
        }
        // Triple-single or triple-double quoted string
        if (b == b'\'' || b == b'"')
            && i + 2 < len
            && bytes[i + 1] == b
            && bytes[i + 2] == b
        {
            let quote = b;
            i += 3;
            while i < len {
                if bytes[i] == b'\n' {
                    line_no += 1;
                    i += 1;
                } else if bytes[i] == b'\\' && i + 1 < len {
                    if bytes[i + 1] == b'\n' {
                        line_no += 1;
                    }
                    i += 2;
                } else if bytes[i] == quote
                    && i + 2 < len
                    && bytes[i + 1] == quote
                    && bytes[i + 2] == quote
                {
                    i += 3;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Single or double quoted string
        if b == b'\'' || b == b'"' {
            let quote = b;
            i += 1;
            while i < len {
                if bytes[i] == b'\n' {
                    line_no += 1;
                    i += 1;
                } else if bytes[i] == b'\\' && i + 1 < len {
                    if bytes[i + 1] == b'\n' {
                        line_no += 1;
                    }
                    i += 2;
                } else if bytes[i] == quote {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }

        match b {
            b'{' | b'[' | b'(' => {
                depth += 1;
                if depth > MAX_NESTING_DEPTH {
                    return Err(SafeYamlError::MaxDepthExceeded {
                        line: Some(line_no),
                    });
                }
            }
            b'}' | b']' | b')' => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
        i += 1;
    }

    Ok(LineIndex::new(input))
}

/// Safely validate and parse a YAML document into a `ParsedYaml`.
pub fn parse_yaml_safe(input: &str, filename: Option<&str>) -> Result<ParsedYaml, SafeYamlError> {
    if let Some(name) = filename {
        validate_filename(name)?;
    }
    if input.len() > MAX_INPUT_BYTES {
        return Err(SafeYamlError::Oversize {
            actual: input.len(),
        });
    }
    if input.contains('\0') {
        return Err(SafeYamlError::NulByte);
    }
    if input.trim().is_empty() {
        return Err(SafeYamlError::EmptyInput);
    }

    // Pre-scan for alias bombs & extreme flow nesting before parser runs
    prescan_yaml(input)?;

    let docs = YamlLoader::load_from_str(input).map_err(|e| SafeYamlError::ParseError {
        message: e.to_string(),
        line: Some(e.marker().line()),
    })?;

    let raw_docs: Vec<Yaml> = docs
        .into_iter()
        .filter(|d| !matches!(d, Yaml::Null))
        .collect();
    if raw_docs.is_empty() {
        return Err(SafeYamlError::EmptyInput);
    }

    // Check AST limits before and after merge expansion across all documents (shared budget)
    let mut node_count = 0usize;
    let mut post_nodes = 0usize;
    let mut expanded_docs = Vec::with_capacity(raw_docs.len());
    for d in raw_docs {
        check_ast_limits(&d, 0, &mut node_count)?;
        let expanded = expand_merge_keys(d, 0)?;
        check_ast_limits(&expanded, 0, &mut post_nodes)?;
        expanded_docs.push(expanded);
    }

    let first = expanded_docs[0].clone();
    Ok(ParsedYaml {
        doc: first,
        docs: expanded_docs,
        line_index: LineIndex::new(input),
    })
}

// --- YAML AST convenience helpers ---

pub fn yaml_hash(node: &Yaml) -> Option<&yaml_rust2::yaml::Hash> {
    match node {
        Yaml::Hash(h) => Some(h),
        _ => None,
    }
}

pub fn yaml_array(node: &Yaml) -> Option<&Vec<Yaml>> {
    match node {
        Yaml::Array(a) => Some(a),
        _ => None,
    }
}

pub fn yaml_get<'a>(node: &'a Yaml, key: &str) -> Option<&'a Yaml> {
    let h = yaml_hash(node)?;
    h.get(&Yaml::String(key.to_string())).or_else(|| {
        // Fallback: in case YAML 1.1 parser treated "on"/"off"/"yes"/"no" as boolean
        if key == "on" {
            h.get(&Yaml::Boolean(true))
        } else {
            None
        }
    })
}

pub fn yaml_scalar_to_string(node: &Yaml) -> Option<String> {
    match node {
        Yaml::String(s) => Some(s.clone()),
        Yaml::Integer(i) => Some(i.to_string()),
        Yaml::Real(r) => Some(r.clone()),
        Yaml::Boolean(b) => Some(b.to_string()),
        Yaml::Null => None,
        _ => None,
    }
}

pub fn yaml_bool(node: &Yaml) -> Option<bool> {
    match node {
        Yaml::Boolean(b) => Some(*b),
        Yaml::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "yes" => Some(true),
            "false" | "no" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

pub fn yaml_u32(node: &Yaml) -> Option<u32> {
    match node {
        Yaml::Integer(i) if *i >= 0 => u32::try_from(*i).ok(),
        Yaml::String(s) => s.trim().parse::<u32>().ok(),
        _ => None,
    }
}

pub fn yaml_string_list(node: &Yaml) -> Vec<String> {
    match node {
        Yaml::Array(arr) => arr
            .iter()
            .filter_map(|item| match item {
                Yaml::Array(inner) => {
                    // GitLab allows nested arrays in script via !reference or anchors
                    let parts: Vec<String> = inner.iter().filter_map(yaml_scalar_to_string).collect();
                    if parts.is_empty() {
                        None
                    } else {
                        Some(parts.join("\n"))
                    }
                }
                other => yaml_scalar_to_string(other),
            })
            .collect(),
        other => yaml_scalar_to_string(other).into_iter().collect(),
    }
}
