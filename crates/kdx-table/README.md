# kdx-table

Finds, downloads, and caches the challenge tables that the handshake of the
Haxial KDX protocol needs.

The tables are Haxial's text, so they ship with no crate of this project. This
one reads a table from a KDX program file, a saved table, or a zip archive of a
KDX program, or downloads such an archive from the Internet Archive. It keeps
the table in the user's cache directory, where every program of this project
looks for it. See [challenge
tables](https://github.com/scottanderson/kdx/blob/main/docs/setup/challenge-tables.md).

```rust,no_run
use kdx_table::Story;

fn table() -> Result<kdx_table::ChallengeTable, Box<dyn std::error::Error>> {
    if let Some(table) = kdx_table::cached(Story::Kdx) {
        return Ok(table);
    }
    let table = kdx_table::fetch(Story::Kdx)?;
    kdx_table::save_to_cache(&table)?;
    Ok(table)
}
```

The functions that load, save, or download a table block on files or the
network. In async code, call them before the runtime starts or in
`tokio::task::spawn_blocking`.

A program with its own way to store a table needs only `ChallengeTable`, from
[kdx-proto](https://crates.io/crates/kdx-proto).

## License

Licensed under either of
[Apache License, Version 2.0](https://github.com/scottanderson/kdx/blob/main/LICENSE-APACHE)
or [MIT license](https://github.com/scottanderson/kdx/blob/main/LICENSE-MIT),
at your option.
