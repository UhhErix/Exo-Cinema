#!/usr/bin/env bash
# Use the native CLI from the official Linux wheel. Its Python wrapper pins
# incompatible MCP and wcmatch versions and is never installed or imported.
set -euo pipefail
export SEMGREP_SEND_METRICS=off
work=$(mktemp -d "$RUNNER_TEMP/semgrep.XXXXXXXX")
wheel="$work/semgrep.whl"
url='https://files.pythonhosted.org/packages/3f/42/7f8434f18c4a915ef59b444d074ad8a57cbec65d45df284f21654f94789d/semgrep-1.190.0-cp310.cp311.cp312.cp313.cp314.cp315.py310.py311.py312.py313.py314.py315-none-manylinux_2_34_x86_64.whl'
digest=6a93bd55b979c9bbb9297bc30d6df287e38ddb77fc4102ea03247075d751cadb
curl -fsSL --proto '=https' --proto-redir '=https' --retry 3 "$url" -o "$wheel"
printf '%s  %s\n' "$digest" "$wheel" | sha256sum --check -
entry='semgrep-1.190.0.data/purelib/semgrep/bin/semgrep-core'
test "$(unzip -Z1 "$wheel" | grep -Fxc "$entry")" = 1
mkdir -p "$work/native/libs"
unzip -p "$wheel" "$entry" > "$work/native/osemgrep"
unzip -jq "$wheel" "${entry%/*}/libs/*" -d "$work/native/libs"
chmod 700 "$work/native/osemgrep"
# Keep the bundled libraries private to the scanner, including tree-sitter.
cat > "$work/osemgrep" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
dir=$(dirname "$0")/native
exec /lib64/ld-linux-x86-64.so.2 --library-path "$dir/libs" "$dir/osemgrep" "$@"
SCRIPT
chmod 700 "$work/osemgrep"
cd "$work"
./osemgrep scan --experimental --version

# The program under test is data. Never execute it.
cat > rule.yml <<'YAML'
rules:
  - id: assignment-in-condition
    message: A condition assigns true instead of comparing it
    severity: ERROR
    languages: [javascript]
    pattern: |
      if ($X = true) { ... }
YAML
echo 'let ready = false; if (ready = true) { console.log(ready); }' > fault.js
echo 'let ready = false; if (ready === true) { console.log(ready); }' > clean.js
./osemgrep scan --experimental --metrics=off --disable-version-check --config rule.yml --sarif fault.js clean.js > proof.sarif
jq -e '
  [.runs[].results[]] as $hits |
  ($hits | length) == 1 and
  ($hits[0].ruleId | endswith("assignment-in-condition")) and
  ($hits[0].locations[0].physicalLocation.artifactLocation.uri | endswith("fault.js"))
' proof.sarif
echo "Semgrep verified the planted assignment and left the comparison clean"
echo "$work" >> "$GITHUB_PATH"
