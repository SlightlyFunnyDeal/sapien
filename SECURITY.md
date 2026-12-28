# Security policy

## Supported versions

Security fixes go into the latest release only, since one maintainer keeps one
line of releases. Update to it to get a fix.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting: on the repository's **Security**
tab, choose **Report a vulnerability**. Don't open a public issue or pull
request for a security problem.

Say which version is affected, how to reproduce the problem, and what an
attacker could do with it. Reports are handled on a best-effort basis and
answered on the report itself. If you want credit, the advisory will name you.

Security bugs are most likely where the game reads what it did not write: the
saves and replays it loads, everything a player sends to `sapiend`, and
everything a server sends to `sapien`.
