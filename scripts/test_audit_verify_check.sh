#!/bin/sh
# Tests for scripts/audit-verify-check.sh against a stub service that gives each answer in turn: the exit code, the
# log line, and that the token is not on curl's command line. The real service is tried by hand (the runbook says when).
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
pid=
trap '[ -n "$pid" ] && kill "$pid" 2>/dev/null; rm -rf "$tmp"' EXIT
fails=0

cat >"$tmp/stub.py" <<'EOF'
import http.server, sys
answers = {"200": '{"intact":true,"rows":7}', "409": '{"intact":false,"first_broken_id":3}',
           "424": '{"intact":false,"tampering_found":false,"error":"key-not-held"}', "403": '{"status":403}'}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        want = open(sys.argv[2]).read().strip()
        ok = self.path == "/api/audit/verify" and self.headers.get("authorization") == "Bearer t0ken"
        code = int(want) if ok else 401
        body = answers.get(want, "{}").encode() if ok else b'{"status":401}'
        self.send_response(code); self.send_header("content-type", "application/json"); self.end_headers()
        self.wfile.write(body)
    def log_message(self, *a): pass
s = http.server.HTTPServer(("127.0.0.1", 0), H)
open(sys.argv[1], "w").write(str(s.server_port))
s.serve_forever()
EOF
python3 "$tmp/stub.py" "$tmp/port" "$tmp/want" &
pid=$!
i=0
while [ ! -s "$tmp/port" ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
port=$(cat "$tmp/port")

check() { # name, answer the stub gives, expected exit, text expected in the log line, token command
  echo "$2" >"$tmp/want"
  code=0
  out=$(EPR_API="http://127.0.0.1:$port" EPR_AUDIT_TOKEN_COMMAND="$5" EPR_AUDIT_VERIFY_LOG="$tmp/log" \
    sh scripts/audit-verify-check.sh 2>&1) || code=$?
  line=$(tail -n 1 "$tmp/log")
  if [ "$code" -ne "$3" ] || ! printf '%s' "$line" | grep -q -- "$4"; then
    echo "FAIL: $1 (exit $code, wanted $3; log: $line; output: $out)"
    fails=$((fails + 1))
  else
    echo "ok: $1"
  fi
}
check "an intact chain exits 0 and is logged" 200 0 ' 200 {"intact":true,"rows":7}' 'echo t0ken'
check "tampering exits 1 and is logged" 409 1 ' 409 {"intact":false,"first_broken_id":3}' 'echo t0ken'
check "a key not held exits 2, not 1" 424 2 ' 424 .*key-not-held' 'echo t0ken'
check "a refusal is no verdict" 403 3 ' 403 ' 'echo t0ken'
check "a wrong token is no verdict" 200 3 ' 401 ' 'echo other'
check "a token command that fails is no verdict" 200 3 ' none .*no token' 'false'
kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null || true; pid=
check "a service that cannot be reached is no verdict" 200 3 ' 000 ' 'echo t0ken'

[ "$(wc -l <"$tmp/log")" -eq 7 ] || { echo "FAIL: one log line per run"; fails=$((fails + 1)); }
grep -q 't0ken' "$tmp/log" && { echo "FAIL: the token was written to the log"; fails=$((fails + 1)); }
# The token goes to curl as a config file on its standard input (-K -), never as an -H argument.
if grep -q -- 'curl.* -H' scripts/audit-verify-check.sh || ! grep -q -- 'curl -sS -K -' scripts/audit-verify-check.sh; then
  echo "FAIL: the token may be on curl's command line"
  fails=$((fails + 1))
fi

[ "$fails" -eq 0 ] || { echo "$fails failed"; exit 1; }
echo "audit-verify-check: all passed"
