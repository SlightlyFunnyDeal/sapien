#!/usr/bin/env bash
# Opens the page in _site in a browser without a window, and fails unless the game
# draws and goes on. BROWSER names a Chrome or a Chromium.
set -euo pipefail
source "$(dirname "$0")/starts.sh"
cd "$(dirname "$0")/../.."

work=$(mktemp -d)
# In a folder, as on GitHub Pages, so an address from the root is not found.
ln -s "$PWD/_site" "$work/sapien"
# Beside it a page that tells the server's log, twice a second, what the game's shows:
# a notice is a paragraph, and the game's picture is a canvas.
cat >"$work/index.html" <<'HTML'
<!doctype html>
<iframe src="sapien/" width="1200" height="800"></iframe>
<script>
  setInterval(() => {
    const page = document.querySelector("iframe").contentDocument;
    const notice = page.querySelector("p")?.textContent;
    const picture = page.querySelector("canvas") ? "/draws" : "/nothing";
    fetch(notice ? `/says/${notice}` : picture);
  }, 500);
</script>
HTML

# The browser's helpers can outlive it and still write to its folder. What rm then
# can't delete says nothing about the page.
trap 'jobs -p | xargs kill; wait; rm -r "$work" || true' EXIT
python3 -m http.server 8765 --bind 127.0.0.1 --directory "$work" >"$work/server.log" 2>&1 &
within 20 curl -fs -o /dev/null http://127.0.0.1:8765/ || fail "the page is not served"
"${BROWSER:-google-chrome}" --headless=new --no-sandbox --mute-audio \
  --use-angle=swiftshader --enable-unsafe-swiftshader --user-data-dir="$work/browser" \
  http://127.0.0.1:8765/ >"$work/browser.log" 2>&1 &

draws() { tail -n 2 "$work/server.log" | grep -q '"GET /draws '; }
within 90 draws && sleep 5 && draws || {
  tail -n 20 "$work/server.log" "$work/browser.log"
  fail "the page does not show the game"
}
echo "the page shows the game"
