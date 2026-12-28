#!/usr/bin/env bash
# Installs a release's .deb or .rpm and starts the game, as root in a distribution's
# bare image, from a checkout the package was copied into. A server beside it, $2, has
# to run there too:
#
#   docker run --rm -v "$PWD:/sapien:ro" -w /sapien debian:13 .github/scripts/linux-smoke.sh \
#     sapien-x86_64-unknown-linux-gnu.deb sapiend-x86_64-unknown-linux-gnu.tar.gz
#
# Nothing the game needs is added to the image, so a library that the package does not
# bring is a game that does not start.
set -euo pipefail
source "$(dirname "$0")/starts.sh"

package=$(realpath "$1")
server=$(realpath "$2")

# Before the package, so the server is seen to need none of what the game brings.
mkdir /tmp/server
tar xzf "$server" -C /tmp/server --strip-components=1
/tmp/server/sapiend --version

case $package in
  *.deb)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update
    apt-get install --yes --no-install-recommends "$package"
    ;;
  *.rpm)
    dnf install --assumeyes --setopt=install_weak_deps=False "$package"
    # For `script`, which the others have.
    dnf install --assumeyes --setopt=install_weak_deps=False util-linux-script
    ;;
  *) fail "$package is neither a .deb nor an .rpm" ;;
esac

sapien --version
starts sapien
