USER := "rmnrp"

repo-create repo_name template="rust":
  #!/bin/bash -eu
  if [ -d "{{repo_name}}" ]; then
    echo "⛔️ Error: Directory '{{repo_name}}' already exists." >&2
    exit 1
  fi
  echo "🚀 Creating directory and initializing new repo..."
  mkdir -p "{{repo_name}}" && cd "{{repo_name}}" && git init -b main
  cp -r ../workspace-utils/templates/{{template}}/* .
  git add . && git commit -m "Initial commit."
  echo "🚀 Creating GitHub repo '{{USER}}/{{repo_name}}' and pushing..."
  gh repo create "{{USER}}/{{repo_name}}" --private --source=. --push
  echo "🚀 Setting origin head to track main..."
  git remote set-head origin main
  echo "✅ Done. Repo '{{repo_name}}' created and pushed."

repo-delete repo_name:
  gh repo delete "{{USER}}/{{repo_name}}" --yes
  rm -rf {{repo_name}}

repo-rename old_name new_name:
  #!/bin/bash -eu
  mv {{old_name}} {{new_name}}
  cd {{new_name}}
  gh repo rename "{{new_name}}" --yes

repo-add repo_name:
  git clone git@github.com:{{USER}}/{{repo_name}}.git

repo-all cmd:
  #!/bin/bash -eu
  find . -type d -name ".git" | sort | while read gitdir; do
    repo=$(dirname "$gitdir")
    echo -e "🚀 ${repo#./}"
    (cd "$repo" && {{cmd}})
    echo ""
  done
