# kdx-server

A library for writing Haxial KDX servers. `Server` runs a server that aims to
behave like KDX Server 1.620. So far it does the login, the user list, the
[session
messages](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/session.md),
the
[accounts and classes](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/accounts.md),
the
[chats](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/chat.md),
private messages, broadcasts,
[news](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/news.md),
the
[connection monitor](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/monitoring.md),
the
[administration messages](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/administration.md),
the
[files](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/files.md)
of a base folder,
[folder access](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/folder-access.md),
and
[downloads and uploads](https://github.com/scottanderson/kdx/blob/main/docs/protocol/transfers.md)
with their speed limits. It refuses plain transfers. It applies the
[flood limits and the ban list](https://github.com/scottanderson/kdx/blob/main/docs/protocol/sequences.md#flood-ban)
of Server 1.620. The other areas are not done yet.

The server leaves storage and some choices to providers, which an application
can replace one at a time:

- `AccountProvider` keeps the accounts and classes.
  `InMemoryAccountProvider` keeps them in memory.
- `ChatProvider` keeps the chats of the chat list. `InMemoryChatProvider`
  keeps them in memory.
- `NewsProvider` keeps the newsgroups and their messages, and takes the
  messages that the archive removes. `InMemoryNewsProvider` keeps them in
  memory.
- `SettingsProvider` keeps the settings when an administrator changes them or a
  user is banned, and gives them back to `Server::new`, which puts them over the
  `ServerConfig` it got. `InMemorySettingsProvider` keeps them in memory.
- `FolderAccessProvider` keeps the folder access items.
  `InMemoryFolderAccessProvider` keeps them in memory.
- `ServerPolicy` sets the version and the default texts. `KdxPolicy` uses the
  original's values.

`Providers::files` is not pluggable. It holds a `FileStore`, which serves the
files under a folder of base folders on the local file system, and keeps a
trash folder. It is `None` by default, and then each user sees an empty root.

The storage traits are async: each `impl` of one takes the
`#[kdx_server::async_trait]` attribute. `Server::new` reads the settings, chats,
newsgroups, and folder access items, and returns an error if a provider can't
read them, so a server never starts with nothing and then saves that over the
stored records.

`Providers::kdx` puts these together, in memory, with the accounts, classes,
chats, newsgroups, and folder access items of a new KDX Server. Start from it
with `..Providers::kdx(password)` and replace the providers you have; do the
same with `..ServerConfig::default()`. Then your code still builds when either
gets a new field.

An application, such as a GUI, watches and controls a running server through
`Server::state`. It lists the users, follows `ServerEvent`s, changes the
`ServerConfig`, and shuts the server down.

```rust,no_run
use kdx_proto::ChallengeTable;
use kdx_server::{Providers, Server, ServerConfig};

async fn run(table: ChallengeTable) -> Result<(), Box<dyn std::error::Error>> {
    let server = Server::new(ServerConfig::default(), Providers::kdx(b"secret"), table)?;
    let mut events = server.state().subscribe();
    tokio::spawn(async move {
        while let Ok(event) = events.recv().await {
            println!("{event:?}");
        }
    });
    server.run("0.0.0.0:10700").await?;
    Ok(())
}
```

`Acceptor` runs the server's side of the handshake on any async stream. The
tracker and the GConsole listener of `kdx-probe` use it.

The server side of the protocol is described in the [client to server
page](https://github.com/scottanderson/kdx/blob/main/docs/protocol/server.md),
and the work is planned in the
[plan](https://github.com/scottanderson/kdx/blob/main/docs/PLAN.md).

## License

Licensed under either of
[Apache License, Version 2.0](https://github.com/scottanderson/kdx/blob/main/LICENSE-APACHE)
or [MIT license](https://github.com/scottanderson/kdx/blob/main/LICENSE-MIT),
at your option.
