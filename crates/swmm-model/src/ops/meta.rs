//! Tag and description of the network objects (see [`crate::meta`]).

use swmm_inp::{Line, SectionKind};

use crate::edit::{EditResult, Tx};
use crate::meta::{def_section, description_len, tag_line, tag_type};
use crate::ops::find_line;
use crate::{Network, ObjRef};

/// Sets the tag of an object; an empty tag removes its `[TAGS]` line.
pub fn set_tag(tx: &mut Tx, net: &Network, r: ObjRef, value: &str) -> EditResult<()> {
    let value = value.trim();
    if value.contains([' ', '\t', ';', '"']) {
        return Err("a tag is one word, without spaces, quotes or ;".into());
    }
    let id = net.id(r).to_string();
    match tag_line(tx.inp(), r.kind, &id) {
        Some((s, l)) if value.is_empty() => tx.remove_line(s, l),
        Some((s, l)) => {
            let mut line = tx.inp().sections()[s].lines()[l].clone();
            if !line.set_token(2, value) {
                let mut t = line.to_vec();
                t.truncate(2);
                t.push(value.to_string());
                line.set_tokens(&t);
            }
            tx.replace_line(s, l, line);
        }
        None if value.is_empty() => {}
        None => {
            tx.append(&SectionKind::Tags, &[tag_type(r.kind), id.as_str(), value]);
        }
    }
    Ok(())
}

/// Sets the description of an object: one `;` comment line per line of text, just above
/// the line that defines it. An empty text removes the description.
pub fn set_description(tx: &mut Tx, net: &Network, r: ObjRef, text: &str) -> EditResult<()> {
    let id = net.id(r);
    let kind = def_section(net, r);
    let (s, l) = find_line(tx.inp(), &kind, &[id]).ok_or_else(|| format!("no line {id} in [{}]", kind.name()))?;
    let old = description_len(tx.inp().sections()[s].lines(), l);
    let ending = tx.inp().line_ending();
    let text = text.trim_matches(['\r', '\n']).trim_end();
    let lines: Vec<Line> = if text.trim().is_empty() {
        Vec::new()
    } else {
        // A line starting with `;` would read back as a column header (`;;`).
        text.lines()
            .map(|t| Line::from_text(format!(";{}", t.trim_end().trim_start_matches(';')), ending, false))
            .collect()
    };
    let current: Vec<&str> = tx.inp().sections()[s].lines()[l - old..l].iter().map(Line::text).collect();
    if current.len() == lines.len() && current.iter().zip(&lines).all(|(a, b)| *a == b.text()) {
        return Ok(());
    }
    tx.splice(s, l - old, old, lines);
    Ok(())
}
