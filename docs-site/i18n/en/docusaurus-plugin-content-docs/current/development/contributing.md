# Contributing

You can help by [reporting issues](https://github.com/jackfahdin/ZzClawTerm/issues), reproducing bugs, reviewing translations, improving examples or contributing code. Include the version, platform, package type, reproduction steps and expected behavior. Follow the [security reporting instructions](https://github.com/jackfahdin/ZzClawTerm/blob/master/SECURITY.md) for sensitive reports.

## Submit a change

1. Read the [repository guidelines](https://github.com/jackfahdin/ZzClawTerm/blob/master/AGENTS.md) and [contribution guide](https://github.com/jackfahdin/ZzClawTerm/blob/master/CONTRIBUTING.md). Branch from `master` in your fork.
2. Use the [architecture guide](./architecture.md) to find the owning crate and add or update behavior tests beside the change. Develop native helpers in the separate plugin workspace.
3. Run the [relevant checks](./setup.md#verify-changes). List the systems tested and remaining gaps. Exercise platform-specific windows, clipboard, IME or terminal interaction on the affected OS.
4. Split commits by concern. Use `type(scope): summary`, for example `fix(terminal): fit completion popup inside split panes`. Target `master` in the pull request and explain the trigger, resulting behavior, related issues and validation.

## Documentation and translations

Keep [all eight application locales](./frontend.md#internationalization) in sync, including interpolation variables. The manual uses matching paths under `docs-site/docs/` for Chinese and `docs-site/i18n/en/docusaurus-plugin-content-docs/current/` for English. Add new pages to `docs-site/sidebars.ts` and follow the [documentation checks](./setup.md#develop-the-documentation-site).

## Connection editor parity

The connection editor and the asset batch editor must keep the same surface. When adding, removing, or renaming a connection setting:

- add the field to the connection editor section that owns it;
- give the batch editor a row with the same label, the same section, and the same default value used for a new connection;
- keep `BATCH_FIELDS_BY_SECTION` exhaustive; a batch field that no protocol section renders is a parity bug;
- run the `editor_surface_parity` tests in `zzclawterm-desktop`, which check field coverage, section reachability, and that `Restore default` writes the value a new connection starts with.

Protocol-specific editor sections compose the shared `editor_surface` primitives. Do not paint a private control shell or copy a control layout into a batch section.

## Dependencies and data compatibility

For [dependency patches](./setup.md#maintain-dependencies), identify the fork, branch, old and new revisions and validation results. Explain compatibility for changes to storage, credentials, backups or sync. Cover prior formats, invalid inputs and failure recovery. Keep real credentials, one-time codes and unredacted terminal data out of commits.

Contributions follow the project's [Apache License 2.0](https://github.com/jackfahdin/ZzClawTerm/blob/master/LICENSE).
