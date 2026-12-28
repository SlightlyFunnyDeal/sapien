# Sourced by the scripts that try what a release has.

# On a line of its own, whatever was printed before, or GitHub doesn't see it.
fail() { printf '\n::error::%s\n' "$*"; exit 1; }

# Waits until the command that follows $1 succeeds, for $1 seconds at most.
within() {
  local seconds=$1
  shift
  for ((i = 0; i < seconds * 5; i++)); do
    if "$@"; then return; fi
    sleep 0.2
  done
  return 1
}

# Starts $1 in a terminal of 144 x 42 cells. It has to draw in 24-bit colour, still
# run five seconds later, and end by Ctrl+C with the screen as it was.
starts() {
  local home colour='48;2;' leave=$'\e[?1049l'
  home=$(mktemp -d)
  touch "$home/drawn"
  local inside="stty rows 42 cols 144; '$1' --data '$home/data'; echo \$? >'$home/ended'"
  # The two kinds of `script` agree on nothing but their name. What is written to 3 are
  # its keys, over a plain pipe: macOS's refuses a named one.
  if [[ $(uname) == Darwin ]]; then
    exec 3> >(script -q /dev/null sh -c "$inside" >"$home/drawn" 2>&1)
  else
    exec 3> >(script -q -c "$inside" /dev/null >"$home/drawn" 2>&1)
  fi

  within 60 grep -aqF "$colour" "$home/drawn" || { cat -v "$home/drawn"; fail "$1 draws nothing"; }
  sleep 5
  [[ ! -e $home/ended ]] || { cat -v "$home/drawn" | tail -c 2000; fail "$1 ended by itself"; }
  printf '\003' >&3
  within 10 test -s "$home/ended" || fail "$1 does not end by Ctrl+C"
  exec 3>&-
  [[ $(<"$home/ended") == 0 ]] || fail "$1 ended with $(<"$home/ended")"
  grep -aqF "$leave" "$home/drawn" || fail "$1 leaves the screen as its own"
  echo "$1 starts, draws and ends"
}
