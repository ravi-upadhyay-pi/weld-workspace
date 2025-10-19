USER := "rmnrp"

git-setup:
    @git config --global alias.lo "log --oneline"
    @git config --global alias.lg "log --graph --decorate --oneline --all"

repo-create repo_name:
    #!/bin/bash -eu
    mkdir -p "{{repo_name}}" && cd "{{repo_name}}"
    if [ ! -d ".git" ]; then
        echo "⛔️ Error: This is not a Git repository. Run 'git init' first." >&2
        exit 1
    elif git remote get-url origin > /dev/null 2>&1; then
        echo "⚠️ Remote 'origin' already exists. Skipping GitHub creation."
        git remote -v
    else
        # Use USER variable (from justfile scope) and repo_name (from recipe argument)
        echo "🚀 Creating GitHub repo '{{USER}}/{{repo_name}}' and pushing..."
        gh repo create "{{USER}}/{{repo_name}}" --private --source=. --push
    fi

repo-remote repo_name:
    cd "{{repo_name}}" && git remote add origin git@github.com:{{USER}}/{{repo_name}}.git

repo-add repo_name:
    git clone git@github.com:{{USER}}/{{repo_name}}.git

repo-remove repo_name:
    rm -rf {{repo_name}}

all cmd:
    #!/bin/bash -eu
    find . -type d -name ".git" | sort | while read gitdir; do
        repo=$(dirname "$gitdir")
        echo -e "🚀 ${repo#./}"
        (cd "$repo" && {{cmd}})
        echo ""
    done
