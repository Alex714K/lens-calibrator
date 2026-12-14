# Lens Calibrator contributor notes

This is a standalone Rust 2024 package. Keep the public API small. The library accepts point pairs and image sizes. Keep file I/O, serialization and export in the CLI. Use the standard library for the estimator, CLI and demo. Discuss a new dependency before adding it.

- Use English for code, docs and commits. Preserve existing changes.
- Work from published specifications and mathematical derivations. Cite the relevant edition and sections. Do not use third-party implementations, vendor output, extracted profiles or measured camera data as reference code, training inputs, constants or fixtures. Follow the [Craft clean-room guidance](https://github.com/storytold/craft-contrib/blob/main/standards/clean-room.md).
- Generate fixtures and diagrams from original, deterministic synthetic inputs. Record authorship, inputs, generation and licensing status in [ATTRIBUTION.md](ATTRIBUTION.md). Keep generated outputs under `target/` except the three documentation SVGs in `docs/demo/`. Verify them with `cargo run --example demo -- --check` and run `cargo run --release --locked --example sweep`.
- Test against an independent forward model on held-out points. Cover numerical failures and invalid coverage. Explain changes to thresholds, units and model order in [MATH.md](MATH.md).
- Run `cargo fmt --check`, `cargo check --all-targets`, `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release` and `cargo run --example demo`. Check the CLI and repeatability for changes to output.
- Review the staged diff and author metadata for privacy. Keep personal data, local paths, private research and credentials out of Git. Licensing and publication are owner decisions.
