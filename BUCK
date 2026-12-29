load("@rules_blood//buck2:defs.bzl", "blood_binary", "blood_library", "blood_lint", "blood_test")

# Shared library package excluding `main.blood` and `*_tests.blood` so the binary and tests both depend on `:lib`.
blood_library(
    name = "lib",
    package_name = "wsu.lib",
    srcs = glob(
        ["src/*.blood"],
        exclude = [
            "src/*_tests.blood",
            "src/main.blood",
        ],
    ),
    caps = [],
)

# Standalone `wsu` CLI executable.
blood_binary(
    name = "wsu",
    srcs = ["src/main.blood"],
    caps = [
        "Env",
        "Stdio",
    ],
    deps = [":lib"],
)

# Unit and integration test suite executed by `buck2 test //:test` (or `UPDATE_GOLDENS=1 buck2 run //:test`).
blood_test(
    name = "test",
    package_name = "wsu.tests",
    srcs = glob(["src/*_tests.blood"]),
    caps = [
        "Env",
        "Fs",
    ],
    data = glob(["golden/**"]),
    deps = [
        ":lib",
        "@blood_golden//:golden",
    ],
)

# Static linter target checking all Blood sources in `src/` via `buck2 test //:lint`.
blood_lint(
    name = "lint",
    package_name = "wsu.lint",
    srcs = glob(["src/*.blood"]),
    caps = [
        "Env",
        "Fs",
        "Stdio",
    ],
    deps = ["@blood_golden//:golden"],
)
