# Contributing

Thanks for helping! Bug reports, ideas and pull requests are all welcome. By taking part, you agree
to follow the [code of conduct](CODE_OF_CONDUCT.md).

## Reporting a bug or suggesting a feature

Open an [issue](https://github.com/Popoch39/better_clickup/issues/new/choose) and pick the template that fits. Search the existing
issues first: someone may already have reported it. A security vulnerability never goes in a public
issue: see [SECURITY.md](SECURITY.md).

## Changing the code

1. For anything bigger than a small fix, open an issue first, so that we agree on the approach
   before you spend time on it.
2. Fork the repository and branch off `main`.
3. Set up the toolchain and run the app as [docs/building.md](docs/building.md) explains.
4. Make your change, then check it the way the release workflow does:

   ```sh
   cargo fmt --check
   cargo clippy --all-targets --locked -- -D warnings
   cargo test --locked
   ```

5. Open a pull request against `main` and fill in its template.

## Conventions

- **English everywhere**: identifiers, comments, commit messages and docs.
- **Domain vocabulary**: [GLOSSARY.md](GLOSSARY.md) defines the terms used in the code (Task, List,
  Status, Workspace…). Use them as written there.
- **Design decisions** are recorded in [docs/adr/](docs/adr). A change that goes against one, or
  makes a new decision of the same weight, comes with a new ADR.
- **Performance is a feature**: the app aims at 120 frames per second. A change to the UI should not
  redraw more than the area that changes.
- **Commits**: a short, clear message in the imperative (`Show the app logo next to the title`).
- **Small pull requests**: one change per pull request, without unrelated refactoring.

## License

Unless you say otherwise, any contribution you submit is licensed as the rest of the project, under
the terms of both the [MIT License](LICENSE-MIT) and the [Apache License 2.0](LICENSE-APACHE),
without any additional terms or conditions.
