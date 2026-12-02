//! Tag and description of the network objects, as the EPA SWMM GUI stores them.
//!
//! - The tag is a line `Node J1 main` of `[TAGS]` (types `Gage`, `Subcatch`, `Node`, `Link`).
//! - The description is the run of comment lines just above the line that defines the
//!   object, each starting with a single `;`. Lines starting with `;;` are column
//!   headers, not descriptions.

use swmm_inp::{InpFile, Line, LineKind, SectionKind};

use crate::ops::find_line;
use crate::{Network, ObjKind, ObjRef};

/// Object type written in the first column of `[TAGS]`.
pub fn tag_type(kind: ObjKind) -> &'static str {
    match kind {
        ObjKind::Node => "Node",
        ObjKind::Link => "Link",
        ObjKind::Subcatchment => "Subcatch",
        ObjKind::Gage => "Gage",
    }
}

/// Section of the line that defines the object.
pub fn def_section(net: &Network, r: ObjRef) -> SectionKind {
    match r.kind {
        ObjKind::Node => net.nodes[r.index as usize].kind.section(),
        ObjKind::Link => net.links[r.index as usize].kind.section(),
        ObjKind::Subcatchment => SectionKind::Subcatchments,
        ObjKind::Gage => SectionKind::Raingages,
    }
}

/// `(section, line)` of the `[TAGS]` line of an object.
pub fn tag_line(inp: &InpFile, kind: ObjKind, id: &str) -> Option<(usize, usize)> {
    find_line(inp, &SectionKind::Tags, &[tag_type(kind), id])
}

/// Tag of an object (empty when it has none).
pub fn tag(inp: &InpFile, net: &Network, r: ObjRef) -> String {
    tag_line(inp, r.kind, net.id(r))
        .and_then(|(s, l)| inp.sections()[s].lines()[l].token(2).map(str::to_string))
        .unwrap_or_default()
}

/// Whether a line is a description line (a comment with a single `;`).
fn is_description(l: &Line) -> bool {
    l.kind() == LineKind::Comment && !l.text().trim_start().starts_with(";;")
}

/// Number of description lines just above line `at` of `lines`.
pub fn description_len(lines: &[Line], at: usize) -> usize {
    lines[..at].iter().rev().take_while(|l| is_description(l)).count()
}

/// Description of an object: its comment lines joined with `\n` (empty when none).
pub fn description(inp: &InpFile, net: &Network, r: ObjRef) -> String {
    let Some((s, l)) = find_line(inp, &def_section(net, r), &[net.id(r)]) else { return String::new() };
    let lines = inp.sections()[s].lines();
    let n = description_len(lines, l);
    lines[l - n..l].iter().map(|x| x.comment().unwrap_or("").trim_end()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "\
[RAINGAGES]
;;Name Format
;;---- ------
;Main gage
RG1 INTENSITY 0:05 1.0 TIMESERIES TS1
[JUNCTIONS]
;;Name Elev
;First line
;Second line
J1 100 2
;; header-like
J2 99 2
[TAGS]
Node J1 main
Gage RG1 rain
";

    #[test]
    fn reads_tags_and_descriptions() {
        let inp = InpFile::parse_str(SRC);
        let net = Network::from_inp(&inp);
        let j1 = ObjRef { kind: ObjKind::Node, index: 0 };
        let j2 = ObjRef { kind: ObjKind::Node, index: 1 };
        let g = ObjRef { kind: ObjKind::Gage, index: 0 };
        assert_eq!(tag(&inp, &net, j1), "main");
        assert_eq!(tag(&inp, &net, j2), "");
        assert_eq!(tag(&inp, &net, g), "rain");
        assert_eq!(description(&inp, &net, j1), "First line\nSecond line");
        assert_eq!(description(&inp, &net, j2), "");
        assert_eq!(description(&inp, &net, g), "Main gage");
    }
}
