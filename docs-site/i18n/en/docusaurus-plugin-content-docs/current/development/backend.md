# Runtime, transport and storage development

Native Rust modules coordinate sessions, files, terminals and persistence. Desktop applies typed results to GPUI state.

## Find the owner

| Change | Main location |
| --- | --- |
| SSH authentication, channels, tunnels, PTYs, Telnet and serial | `zzclawterm-transport`; Mosh and ET protocol state lives in `zzclawterm-mosh` and `zzclawterm-et`. |
| SFTP directories, file operations, transfer policies and external editing | `zzclawterm-files`; desktop owns navigation, caches, targets and upload jobs. |
| Metrics, processes, containers and accelerators | `zzclawterm-remote-ops`; desktop owns the SSH lease and caches. |
| Control sequences, grid and encodings | `zzclawterm-terminal`; `zzclawterm-terminal-runtime` handles frame queues, chunked search and event bridging. |
| Recording, transcripts, rotation and history search | `zzclawterm-recording`; desktop controls lifecycle and playback UI. |
| Protocol helpers, remote desktops and browser | [Native components and process boundaries](./architecture.md#native-components-and-process-boundaries) |

## Session events and cancellation

`SessionManager` in `zzclawterm-transport` manages terminal sessions. `SessionEvent` carries output, working directory changes, command acknowledgments, exits and errors. Preserve byte order and use bounded queues for backpressure. On close, cancel the session and wake waiters before closing channels and reaping workers. Other sessions must continue unaffected.

Run blocking operations in a dedicated runtime or worker. Desktop checks session identity and generation before applying results. Workers must not mutate GPUI state directly, and render paths must not block.

## StoreRuntime and persistence

`zzclawterm_store::StoreRuntime` owns the database worker. The desktop submits typed `StoreRequest` implementations through `StoreUiClient` or `StoreBlockingClient`, then updates UI state from the task result.

Database implementation is grouped under `zzclawterm-store/src/storage/`. Storage changes preserve:

- Existing redb table names, keys, and document keys
- Serialized field names and unknown-field handling
- Master-key wrapping, encryption prefixes, and fallback decryption
- `.zz` backups, portable snapshots, and legacy format compatibility readers
- Existing user data until replacement data has passed validation

Pure compatibility models and policies belong in `zzclawterm-core`; database transactions, file I/O, and compatibility readers belong in `zzclawterm-store`.

See the [data directory contract](https://github.com/jackfahdin/ZzClawTerm/blob/master/crates/zzclawterm-store/DATA_DIRECTORY.md) for migration, verification and recovery. `zzclawterm-sync` owns the sync protocol and policies. `zzclawterm-cloud-storage` owns provider requests. Decrypt, parse and validate cloud data before applying it locally.

## AI, translation and updates

`zzclawterm-ai-client` handles provider requests and streamed responses. `zzclawterm-agent-client` supervises external agents. `zzclawterm-mcp-host` runs the local MCP service. Desktop coordinates approvals, target validation and execution. Translation requests belong to `zzclawterm-translation-client`. Application checks, package verification and recovery belong to `zzclawterm-updater`.

## Tests

Test behavior, failure, cancellation and shutdown in the owning crate. For storage, cover round trips, historical formats, wrong passwords and corrupted data. Keep credentials and real terminal data out of logs, test output and errors. Run helper lifecycle tests separately in the [plugin workspace](./setup.md#debug-native-components).
