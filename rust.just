import 'vars.just'
mod git 'git.just'

RUST_PATCH_BASE_URL := "https://github.com/" + GIT_USER + "/"

create crate_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  just git::create {{crate_name}} rust
  just rust::add_to_cargo {{crate_name}}

add crate_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  just git::add {{crate_name}}
  just rust::add_to_cargo {{crate_name}}

remove crate_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  rm -rf {{crate_name}}
  just rust::remove_from_cargo {{crate_name}}

add_to_cargo crate_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  REAL_PATH=$(readlink -f Cargo.toml)
  sed -i '/^\s*members\s*=\s*\[/a \  "{{crate_name}}",' $REAL_PATH
  echo "" >> Cargo.toml
  echo "[patch.\"{{RUST_PATCH_BASE_URL}}{{crate_name}}\"]" >> $REAL_PATH
  echo "{{crate_name}} = { path = \"{{crate_name}}\" }" >> $REAL_PATH

remove_from_cargo crate_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  REAL_PATH=$(readlink -f Cargo.toml)
  sed -i '/^\s*"{{crate_name}}",/d' $REAL_PATH
  sed -i '/^\[patch\..*\/{{crate_name}}\"\]/,+1d' $REAL_PATH
  sed -i -e :a -e '/^\s*$/{$d;N;ba' -e '}' $REAL_PATH
