import 'vars.just'
mod git 'git.just'

create package_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  just git::create {{package_name}} typescript
  just bun::add_to_package {{package_name}}

add package_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  just git::add {{package_name}}
  just bun::add_to_package {{package_name}}

remove package_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  rm -rf {{package_name}}
  just bun::remove_from_package {{package_name}}

add_to_package package_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  REAL_PATH=$(readlink -f package.json)
  sed -i '/^\s*"workspaces":\s*\[/a \    "{{package_name}}",' $REAL_PATH
  sed -i '/^\s*"overrides":\s*{/a \    "{{package_name}}": "./{{package_name}}",' $REAL_PATH

remove_from_package package_name:
  #!/bin/bash -eu
  cd {{invocation_directory()}}
  REAL_PATH=$(readlink -f package.json)
  sed -i '/^\s*"{{package_name}}".*$/d' $REAL_PATH
