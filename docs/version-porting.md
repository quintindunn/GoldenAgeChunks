# Procedure for Adding the Next Minecraft Version

This project adds Minecraft versions incrementally. Each version is treated as
an independent compatibility target, even when it can reuse an existing
terrain or population implementation.

The local `MinecraftVersions` checkout is a read-only reference. It is used to
inspect source and run the original compiled classes for differential tests;
the application repository is the only repository changed by this procedure.

## 1. Create an isolated branch

Start from a clean working tree and create a branch using the project branch
prefix:

```sh
git status
git switch -c codex/<version>-port
```

Keep the version work on this branch until its tests, benchmarks, and API
behavior are complete.

## 2. Identify the reference checkout and Java runtime

Find the matching branch in the local `MinecraftVersions` repository. Record
the exact branch, commit, and location of its compiled classes. Do not assume
that the newest installed Java is correct: old Minecraft versions generally
require Java 8, while later versions may require a newer runtime.

The validation scripts use the shared runtime selector:

```sh
source tools/validate/java_runtime.sh
select_java_runtime <required-major>
echo "$JAVA_BIN"
echo "$JAVAC_BIN"
```

If the required runtime is missing, install it before writing the validator.
The validator must select the version explicitly rather than silently using
whatever `java` happens to be on `PATH`.

## 3. Compare the version before changing Rust code

Inspect the reference implementation for these boundaries:

1. seed parsing and Java random behavior;
2. terrain density, noise generators, and surface replacement;
3. cave carving;
4. population ordering and RNG advancement;
5. structures and structure placement;
6. world-level settings such as `snowCovered`; and
7. block IDs, height limits, and chunk storage layout.

Classify the version as one of the following:

- **fully compatible:** it shares terrain and population behavior;
- **terrain-compatible:** terrain/caves match, but population or settings
  differ; or
- **algorithmically different:** it needs a new generator implementation.

Do not duplicate a generator merely because the version number changed. Every
available branch still gets a row in the alpha compatibility matrix and a
reference test. If the terrain/generation sources are unchanged, the row must
point at the already verified Rust implementation and the full chunk test must
prove that terrain, caves, and all block-backed features remain byte-identical.
Only add a version-specific implementation when that differential test fails
or the source introduces a genuinely new generation path.

## 4. Add compatibility tests first

Before implementation, add a version-specific test or validator. At minimum,
cover multiple seeds, positive and negative chunk coordinates, a distant
coordinate, and every relevant world-level flag. Use the original compiled
classes as the oracle when possible and compare the complete block array, not
just a rendered surface.

For an unchanged terrain implementation, the test should explicitly guarantee
that the new version produces the same terrain/cave bytes as the already
validated version. For a changed population pass, add a separate populated
comparison so terrain compatibility is not hidden by population differences.

The existing validators are the templates:

```sh
bash tools/validate_a104.sh /path/to/MinecraftVersions-a1.0.4
bash tools/validate_a104_population.sh /path/to/MinecraftVersions-a1.0.4
bash tools/validate_a105.sh /path/to/MinecraftVersions-a1.0.5-reference
```

Use a temporary adapter under `tools/validate_<version>/` when the original
classes need a small Java entry point to dump a chunk. The adapter should only
read the reference classes and write deterministic bytes to stdout.

For mapping changes across the alpha releases, use the generic adapters under
[`tools/validate_alpha/`](../tools/validate_alpha/). Run the complete matrix
with explicit branch-to-checkout mappings, for example:

```sh
bash tools/validate_alpha_matrix.sh \
  a1.0.17_03=/tmp/MinecraftVersions-a1.0.17_03 \
  a1.1.2_01=/tmp/MinecraftVersions-a1.1.2_01 \
  a1.2.3=/tmp/MinecraftVersions-a1.2.3
```

The matrix compares full 32,768-byte chunks for both unpopulated and populated
queries. That means ores, trees, vegetation, dungeons, liquids, clay, and reeds
are tested as block edits rather than merely checking that an overlay endpoint
returns JSON. Monoliths are tested separately with
`tools/test_monolith_boundary.sh`, because they are terrain anomalies and are
not population blocks. The first available post-removal branch in the current
reference set is a1.2.3; it is the runtime boundary test for the alpha 1.2.0
monolith removal.

## 5. Implement the smallest version boundary

Keep shared behavior in shared modules and isolate version-specific behavior
behind a clear version choice. A version addition should normally touch only
the relevant algorithm module, the public version dispatch, tests, and the
viewer option.

Preserve the generation-cost rules:

- no feature overlays means terrain generation only;
- caves run only for an API/query that requires cave data;
- population stages run only through the last requested feature, while still
  advancing RNG exactly when a later requested stage depends on it;
- structures must never be dropped by visual LOD or feature sampling; and
- a feature query should generate only the chunks and stages needed for that
  query.

The Rust API remains the source of truth. The HTTP layer should select the
version and translate request parameters, not contain generation algorithms.
Update [`docs/api.md`](api.md) if the new version adds public methods,
parameters, or result fields.

## 6. Add version and HTTP integration coverage

For every newly selectable version, verify:

- the version is accepted by the Rust-facing dispatch;
- the HTTP map endpoint selects it correctly;
- omitted `layers` requests terrain only;
- each enabled layer returns the expected feature points;
- exact structure queries remain exact at every supported LOD; and
- invalid or unknown versions retain the documented fallback behavior.

Run the complete test suite:

```sh
cargo test
```

Before opening a PR, also rerun every available compiled-reference validator
for the supported versions. This catches a regression in an older shared
generator even when the new version's code is isolated. If a reference
checkout is not present locally, record it as unavailable rather than
claiming that version's differential test passed.

If the browser supports the new version, test the actual local viewer as well:
select the version, enter a fixed seed, pan across chunk boundaries, change
zoom/LOD, toggle overlays, and confirm that re-rendering does not leave stale
features from the previous version.

## 7. Benchmark the version independently

Run the same ten workloads used for the existing version comparison:

```sh
cargo run --release --bin benchmark_versions
```

Record the new results in
[`benchmarks/version-benchmarks.md`](../benchmarks/version-benchmarks.md).
Keep seeds, chunk ranges, enabled overlays, LOD, and build profile identical
between versions. Report whether the implementation is shared or version
specific so a benchmark difference is interpretable.

For meaningful optimization work, also compare at least these two cases:

- terrain-only, with no overlays; and
- the same range with all supported overlays enabled.

Never report an all-overlay result as the terrain-only result.

## 8. Review, validate, and commit in small units

Before committing:

```sh
git diff --check
cargo fmt --all -- --check
cargo test
git status
```

Run the full available reference differential-validation matrix after the Rust
tests. Review the diff
for accidental changes to the reference checkout, generated files, or
unrelated versions.

Prefer separate commits with descriptive messages, for example:

1. `test: validate <version> against reference`
2. `feat: add <version> generator dispatch`
3. `test: cover <version> HTTP and Rust APIs`
4. `bench: record <version> generation results`
5. `docs: document <version> support`

After the branch is complete, summarize the reference branch/commit, Java
runtime, compatibility classification, validators run, benchmark results, and
any known limitations.

## 9. Merge into `main`

Do not merge until the branch is clean and all version-specific validation has
passed. A local-only Git repository cannot create a pull request by itself; it
needs a configured hosted remote such as GitHub or Forgejo and credentials with
permission to push and open the PR. If such a remote is configured, push the
branch and open a PR targeting `main`:

```sh
git push --set-upstream origin codex/<version>-port
```

The PR description should include the compatibility classification, reference
checkout and Java runtime, differential-test results, benchmark results, and
known limitations. Review the complete diff, confirm that the reference
checkout was not changed, and wait for the normal CI checks and review before
merging.

For a local-only repository, merge the completed branch directly:

```sh
git switch main
git merge --no-ff codex/<version>-port
```

Resolve conflicts by preserving the version's tests and the project's
generation-cost rules. After the merge, run the tests and relevant reference
validator again from `main`:

```sh
cargo test
bash tools/validate_<version>.sh /path/to/MinecraftVersions-<version>
git status
```

Only delete the feature branch after the merged `main` branch is verified:

```sh
git branch -d codex/<version>-port
```

If a remote branch or pull request was used, remove the remote branch only
after the merge has been confirmed and the project’s branch-retention policy
allows it.

## Definition of done

A version is ready when all of the following are true:

- the source and compiled reference implementation were inspected;
- the required Java runtime is selected explicitly;
- terrain and population compatibility is either proven or implemented;
- exact differential tests pass for representative chunks and flags;
- Rust and HTTP integration tests pass;
- the viewer can select the version without stale state;
- terrain-only and overlay-enabled benchmarks are recorded; and
- the API and version-porting documentation describe the resulting behavior;
- the branch has been reviewed and merged into `main`; and
- the merged `main` branch passes the final test and validation run.
