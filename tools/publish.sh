#!/usr/bin/env bash
# One-time setup: GitHub repo + CI + COPR package, then installs WhatsTauri from COPR.
# Safe to run again: every step checks what already exists.
#
#   ./tools/publish.sh
#
# Afterwards a push to main is all it takes: CI tests it on Fedora, moves `stable`,
# and asks COPR to build; `sudo dnf upgrade` brings it to every machine.
set -euo pipefail
cd "$(dirname "$0")/.."

REPO_NAME=whatstauri
PKG=whatstauri
CHROOTS=(fedora-45-x86_64)

say()  { printf '\n\033[1;36m==> %s\033[0m\n' "$*"; }
fail() { printf '\n\033[1;31m✗ %s\033[0m\n' "$*" >&2; exit 1; }

# ---------------------------------------------------------------- tools
say "Tools (gh, copr-cli, git)"
need=()
command -v gh >/dev/null       || need+=(gh)
command -v copr-cli >/dev/null || need+=(copr-cli)
command -v git >/dev/null      || need+=(git)
if ((${#need[@]})); then sudo dnf install -y "${need[@]}"; fi

# A half-enabled COPR repo makes every dnf command fail; drop it until the package exists.
sudo dnf copr remove -y omarmaarouf18/whatstauri >/dev/null 2>&1 || true

# ---------------------------------------------------------------- logins
say "GitHub login"
if ! gh auth status -h github.com >/dev/null 2>&1; then
  gh auth login -h github.com -p https -w -s workflow
elif ! gh auth status -h github.com 2>&1 | grep -q "'workflow'\|workflow"; then
  gh auth refresh -h github.com -s workflow   # needed to push .github/workflows
fi
gh auth setup-git
GH_USER=$(gh api user -q .login)
echo "GitHub: $GH_USER"

say "COPR login"
until COPR_USER=$(copr-cli whoami 2>/dev/null); do
  cat <<MSG
COPR needs an API token (once, valid for 180 days):
  1. A browser opens https://copr.fedorainfracloud.org/api/ — log in with your Fedora account.
  2. Copy the whole [copr-cli] block it shows into ~/.config/copr
MSG
  xdg-open https://copr.fedorainfracloud.org/api/ >/dev/null 2>&1 || true
  read -rp "Press Enter when ~/.config/copr is saved… "
done
echo "COPR: $COPR_USER"

# ---------------------------------------------------------------- COPR project + package
say "COPR project $COPR_USER/$REPO_NAME"
chroot_args=(); for c in "${CHROOTS[@]}"; do chroot_args+=(--chroot "$c"); done
if ! copr-cli get-chroot "$REPO_NAME/${CHROOTS[0]}" >/dev/null 2>&1; then
  copr-cli create "$REPO_NAME" "${chroot_args[@]}" \
    --description "WhatsApp for Hyprland + Noctalia: WhatsApp Web in WebKitGTK, feeling like a native app." \
    --instructions "sudo dnf copr enable $COPR_USER/$REPO_NAME && sudo dnf install $PKG"
else
  echo "exists"
fi

scm_args=(--name "$PKG" --clone-url "https://github.com/$GH_USER/$REPO_NAME.git"
          --commit stable --method make_srpm --webhook-rebuild off)
if copr-cli get-package "$REPO_NAME" --name "$PKG" >/dev/null 2>&1; then
  copr-cli edit-package-scm "$REPO_NAME" "${scm_args[@]}"
else
  copr-cli add-package-scm "$REPO_NAME" "${scm_args[@]}"
fi

# ---------------------------------------------------------------- git + GitHub
say "Git repository"
grep -qx '_to_delete/' .gitignore 2>/dev/null || echo '_to_delete/' >> .gitignore
if [ ! -d .git ]; then
  git init -q -b main
fi
# Commits need a name and email; use the GitHub account's if git has none yet.
git config user.email >/dev/null || git config user.email "$GH_USER@users.noreply.github.com"
git config user.name  >/dev/null || git config user.name "$(gh api user -q '.name // .login')"
git add -A
if ! git diff --cached --quiet; then
  git commit -q -F - <<MSG
WhatsTauri: WhatsApp in WebKitGTK for Hyprland + Noctalia

Native-feeling WhatsApp Web wrapper (Tauri 2, no Chromium): notifications, tray,
responsive layout, drag and drop, spell checking; packaged for Fedora via COPR.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01UvtFiniuZaVtsjPYvoMUHC
MSG
fi

say "GitHub repo $GH_USER/$REPO_NAME"
if ! gh repo view "$GH_USER/$REPO_NAME" >/dev/null 2>&1; then
  gh repo create "$GH_USER/$REPO_NAME" --public \
    --description "WhatsApp for Hyprland + Noctalia — WhatsApp Web in WebKitGTK, no Chromium" \
    --source=. --remote=origin
fi
git remote get-url origin >/dev/null 2>&1 || git remote add origin "https://github.com/$GH_USER/$REPO_NAME.git"
git push -u origin main

# ---------------------------------------------------------------- CI
say "Waiting for CI (test + build on Fedora 45, a few minutes)"
sleep 8
run_id=$(gh run list -R "$GH_USER/$REPO_NAME" --branch main --workflow ci.yml --limit 1 \
         --json databaseId -q '.[0].databaseId')
[ -n "$run_id" ] || fail "CI didn't start; check the Actions tab on GitHub"
gh run watch -R "$GH_USER/$REPO_NAME" "$run_id" --exit-status \
  || fail "CI failed: gh run view -R $GH_USER/$REPO_NAME $run_id --log-failed"

# ---------------------------------------------------------------- first package build
say "COPR build (from the stable branch)"
copr-cli build-package "$REPO_NAME" --name "$PKG" \
  || fail "COPR build failed: https://copr.fedorainfracloud.org/coprs/$COPR_USER/$REPO_NAME/builds/"

say "Future pushes build automatically"
gh secret set COPR_CONFIG -R "$GH_USER/$REPO_NAME" < "$HOME/.config/copr"

# ---------------------------------------------------------------- install
say "Install"
sudo dnf copr enable -y "$COPR_USER/$REPO_NAME"
sudo dnf install -y "$PKG"

cat <<DONE

Done. WhatsTauri is installed from COPR.
  Open:      "WhatsTauri" in the launcher, or: whatstauri
  Shortcut:  copy /usr/share/whatstauri/whatstauri.lua into ~/.config/hypr/user.lua
  Updates:   sudo dnf upgrade   (every push to main that passes CI)
  COPR token expires in 180 days: renew ~/.config/copr, then
             gh secret set COPR_CONFIG -R $GH_USER/$REPO_NAME < ~/.config/copr
DONE
