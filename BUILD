repo(name: "weld_workspace")

git_dep(
    name: "rules_blood",
    url: "https://github.com/ravi-upadhyay-pi/rules-blood.git",
    rev: "0a844de04cbbd20c9f97502fcbbd27e2cd638252",
)

git_dep(
    name: "blood_golden",
    url: "https://github.com/ravi-upadhyay-pi/blood-golden.git",
    rev: "b039808ba1d33fc0baf191b4bf3d0e41c95c49d7",
)

load("@rules_blood//rules:defs.weld", blood)

// Blood capability effects granted to `ww` packages (wall clock, env vars, filesystem, subprocesses, stdio).
const CAPS: Vec<str> = [
    "Clock",
    "Env",
    "Fs",
    "Process",
    "Stdio",
]

// Shared library package excluding `main.blood` and `*_tests.blood` so the binary and tests both depend on `:lib`.
blood.blood_library(
    name: "lib",
    package_name: "ww.lib",
    srcs: glob(
        ["src/*.blood"],
        exclude: [
            "src/*_tests.blood",
            "src/main.blood",
        ],
    ),
    caps: CAPS,
)

// Standalone `ww` CLI executable.
blood.blood_binary(
    name: "ww",
    srcs: ["src/main.blood"],
    caps: CAPS,
    deps: [":lib"],
)

// Unit and integration test suite executed by `weld test //:test`.
blood.blood_test(
    name: "test",
    package_name: "ww.tests",
    srcs: glob(["src/*_tests.blood"]),
    caps: CAPS,
    data: glob(["golden/**"]),
    deps: [
        ":lib",
        "@blood_golden//:golden",
    ],
)

// Static linter target checking all Blood sources in `src/` via `weld test //:lint`.
blood.blood_lint(
    name: "lint",
    package_name: "ww.lint",
    srcs: glob(["src/*.blood"]),
    caps: CAPS,
    deps: ["@blood_golden//:golden"],
)
