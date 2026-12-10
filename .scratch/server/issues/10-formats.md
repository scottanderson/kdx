# Read and write the original's files in kdx-formats

Status: ready-for-human
Type: task

Readers and writers of the original server's files exist, with docs of the
formats, but are not merged yet. Merge them as `kdx-formats`, a name now
reserved on crates.io: the files hold accounts, news, the catalog, the history,
and themes, and the name matches the folder of their docs. Only programs use
it, as issue 12 says.

Done when `kdx-formats` reads and writes each file of a Server 1.620 data
folder byte for byte.
