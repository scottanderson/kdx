//! Checks that each [`fields!`](crate::fields) list prints the fields of its struct table in
//! `docs/protocol/`, in the same order and under the same names.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::fields::LISTS;

/// One row of a struct table.
struct Row {
    field: String,
    notes: String,
}

/// Every struct table under `docs/protocol/`, by caption name.
fn tables() -> BTreeMap<String, Vec<Row>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/protocol");
    let mut files = Vec::new();
    markdown(&root, &mut files);
    let mut tables = BTreeMap::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let Some(name) = line
                .strip_prefix("Struct `")
                .and_then(|rest| rest.split_once('`'))
                .map(|(name, _)| name.to_owned())
            else {
                continue;
            };
            let rows = lines
                .by_ref()
                .skip_while(|l| !l.starts_with('|'))
                .take_while(|l| l.starts_with('|'))
                .skip(2)
                .map(|l| {
                    let cells: Vec<&str> = l.splitn(6, '|').collect();
                    Row {
                        field: cells[4].trim().trim_matches('`').to_owned(),
                        notes: cells[5].to_owned(),
                    }
                })
                .collect();
            let previous = tables.insert(name.clone(), rows);
            assert!(
                previous.is_none(),
                "{}: second table for {name}",
                file.display()
            );
        }
    }
    tables
}

fn markdown(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            markdown(&path, files);
        } else if path.extension().is_some_and(|e| e == "md") {
            files.push(path);
        }
    }
}

/// Rust types that print under a table of another name, for each message that uses them.
const ALIASES: &[(&str, &[&str])] = &[
    (
        "NewsgroupId",
        &["DeleteNewsgroup", "GetNewsgroup", "GetNewsMessages"],
    ),
    ("NewsMessageId", &["GetNewsMessage", "DeleteNewsMessage"]),
];

/// Rows that `kdx-proto` skips without checking, so there is nothing to print.
const SKIPPED: &[(&str, &str)] = &[
    ("Hello", "ignored"),
    ("Hello", "padding"),
    ("Proof", "ignored"),
];

/// Whether `notes` says that Rust field `name` holds the row.
fn names_rust(notes: &str, name: &str) -> bool {
    notes.contains(&format!("Rust `{name}`"))
}

/// What is wrong with printing `printed` for the struct `table` that has `rows`.
fn compare(table: &str, printed: &[&str], rows: &[Row]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut covered = vec![false; rows.len()];
    let mut at = 0;
    for &name in printed {
        let found = rows[at..]
            .iter()
            .position(|r| r.field == name || names_rust(&r.notes, name));
        match found {
            Some(i) => {
                at += i;
                covered[at] = true;
            }
            None => problems.push(format!(
                "{table}: `{name}` is not in the table after row {at}"
            )),
        }
    }
    let fields: Vec<&str> = rows.iter().map(|r| r.field.as_str()).collect();
    for (row, covered) in rows.iter().zip(covered) {
        let field = row.field.as_str();
        let is_length = field
            .strip_suffix("_len")
            .or_else(|| field.strip_suffix("_count"))
            .is_some_and(|counted| fields.contains(&counted));
        let held = printed.iter().any(|name| names_rust(&row.notes, name));
        if !covered
            && !is_length
            && !held
            && !row.notes.contains("not stored")
            && !SKIPPED.contains(&(table, field))
        {
            problems.push(format!("{table}: `{field}` is not printed"));
        }
    }
    problems
}

#[test]
fn field_lists_follow_the_struct_tables() {
    let tables = tables();
    let mut problems = Vec::new();
    for &(name, printed) in LISTS {
        let own = [name];
        let names = ALIASES
            .iter()
            .find(|(rust, _)| *rust == name)
            .map_or(&own[..], |(_, tables)| tables);
        for &table in names {
            match tables.get(table) {
                Some(rows) => problems.extend(compare(table, printed, rows)),
                None => problems.push(format!("{table}: no struct table")),
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
