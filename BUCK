load("@rules_blood//buck2:defs.bzl", "blood_binary", "blood_library", "blood_lint", "blood_test")

CAPS = [
    "Clock",
    "Env",
    "Fs",
    "Process",
    "Stdio",
]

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
    caps = CAPS,
)

blood_binary(
    name = "wsu",
    srcs = ["src/main.blood"],
    caps = CAPS,
    deps = [":lib"],
)

blood_test(
    name = "test",
    package_name = "wsu.tests",
    srcs = glob(["src/*_tests.blood"]),
    caps = CAPS,
    deps = [":lib"],
)

blood_lint(
    name = "lint",
    package_name = "wsu.lint",
    srcs = glob(["src/*.blood"]),
    caps = CAPS,
)
