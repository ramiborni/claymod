#!/bin/sh
# Runs after the .deb / .rpm / Arch package is installed. Registration is per user (it needs the
# extension ID and the terminal's PATH), so the package only says what to do next.
cat <<'EOF'
claymod-bridge is installed in /usr/bin. To connect it to Claymod, open Claymod settings >
Local agent > Set up claymod-bridge, and run the command shown there as your normal user, in a
terminal where your agent CLI (claude, codex, gemini or agy) works:

  claymod-bridge install --extension-id <id>
EOF
exit 0
