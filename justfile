install:
  cargo install --path .

check:
  cargo check

build:
  cargo build

format-check:
  cargo fmt --check

format-fix:
  cargo fmt

lint-check:
  cargo clippy -- -D warnings

lint-fix:
  cargo clippy --fix --allow-dirty
