#!/usr/bin/env bash
# Unzips a release's Windows or macOS file, $1, and starts the game, on a hosted machine
# of that system, which RUNNER_OS names.
set -euo pipefail
source "$(dirname "$0")/starts.sh"

if [[ $RUNNER_OS == Windows ]]; then
  pwsh -Command Expand-Archive "$1" unzipped
  unzipped/sapien --version
  # It gets a console of its own, which this one can't look into: it has to go on.
  pwsh -Command '
    $game = Start-Process unzipped/sapien.exe -ArgumentList "--data", "played" -PassThru
    Start-Sleep 15
    if ($game.HasExited) { throw "sapien.exe ended by itself with $($game.ExitCode)" }
    Stop-Process $game
    "sapien.exe starts and goes on"'
else
  unzip -q "$1" -d unzipped
  game=unzipped/$(basename "$1" .zip)/sapien
  "$game" --version
  starts "$PWD/$game"
fi
