# setup-buck2

Installs Buck2 (cached via `actions/cache@v4`) and optionally starts a localhost `bazel-remote` REAPI action cache + CAS persisted across CI runs via `actions/cache@v4`.

Zero repository or local developer config changes are required: CI caching is wired solely through a runner-local `.buckconfig.local` and `.buck2-ci-cache/` cell (both excluded via `.git/info/exclude`).

## Usage

```yaml
steps:
  - uses: actions/checkout@v4
  - uses: ravi-upadhyay-pi/workspace-utils/.github/actions/setup-buck2@main
  - run: |
      buck2 build //...
      buck2 test //...
```

## Inputs

| Input | Default | Description |
|---|---|---|
| `buck2-version` | `2026-12-15` | Buck2 release tag to install. |
| `bazel-remote-version` | `2.6.4` | `bazel-remote` version (without leading `v`). |
| `cache-key-prefix` | `buck2-re` | Cache key prefix for the REAPI cache directory. |
| `enable-cache` | `true` | Set to `'false'` to install Buck2 only, without `bazel-remote`. |
| `max-cache-gb` | `4` | Max on-disk cache size in GiB for `bazel-remote` LRU eviction. |
| `working-directory` | `.` | Buck2 project root containing `.buckconfig`. |

## Notes

- Run `actions/checkout` before this action so `.buckconfig` is present.
- If a later step also writes to `.buckconfig.local`, append (`>> .buckconfig.local`) instead of overwriting (`>`).
- Supports both repos using `prelude` (`prelude//platforms:default`) and minimal Buck2 repos without `prelude`.
