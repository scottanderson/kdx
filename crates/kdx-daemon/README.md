# kdx-daemon

A KDX server, built on [kdx-server](https://crates.io/crates/kdx-server). It
keeps its accounts, chats, news, folder access, settings, and files in a data
folder.

```sh
kdx table fetch                       # once, to get the challenge table
KDX_ADMIN_PASSWORD=... kdx-daemon --data kdx-data --name 'My Server'
```

The first run makes the data folder with the records of a new KDX Server and
an `admin` account with the password you give. Later runs need no password.
The settings, such as the name, the port, the greeting, and the bans, stay in
the data folder. An administrator can change them from a client, and
`--name`, `--description`, `--greeting`, and `--port` change them from the
command line. The server listens on its port, 10700 for a new server, and also
on the file transfer port if the settings give one.

Users browse the files in `files` in the data folder. It holds a base folder
for each account that has one, and `Default` for the rest. Deleted items go to
`trash`.

`RUST_LOG` sets how much it logs. Ctrl-C closes every connection and stops the
server.

The crate is also a library. `kdx_daemon::open` returns `Providers` that keep
the records in a data folder, so another program, such as a GUI, can run the
same server on the same data. `Server::new` then reads the settings from the
folder too. Only one process at a time may use a data folder: each one keeps the
records in memory and writes a whole file after each change, so two would lose
each other's changes.

The program's own dependencies, such as `clap`, are behind the `cli` feature,
which is on by default. A program that uses only the library can turn it off:

```sh
cargo add kdx-daemon --no-default-features
```

If a record file can't be read, the server does not start, and the file stays
as it is.

Each record file starts with `KDXD` and a format version. The records in it
are mostly the wire encodings of `kdx-proto`. The format can change until
version 1.0. Only the owner may read the record files, because the accounts file
holds the password keys.

The work is planned in the
[plan](https://github.com/scottanderson/kdx/blob/main/docs/PLAN.md).

## License

Licensed under either of
[Apache License, Version 2.0](https://github.com/scottanderson/kdx/blob/main/LICENSE-APACHE)
or [MIT license](https://github.com/scottanderson/kdx/blob/main/LICENSE-MIT),
at your option.
