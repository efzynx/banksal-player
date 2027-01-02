# Security Policy

## Supported Versions

BANKSAL Player is in beta. Security fixes are applied to the `beta`
branch and included in the next beta preview or stable release. Once
stable releases are published from `main`, only the latest stable release
and the current `beta` branch are supported; older preview builds do not
receive fixes.

## Reporting a Vulnerability

Please report vulnerabilities privately through GitHub Security
Advisories for this repository (**Security** tab, then **Report a
vulnerability**), if that option is available. Include the affected
platform and build, the server type involved (hosted or self-hosted),
steps to reproduce, and the impact you observed.

If private reporting is not available, open a GitHub issue that describes
the problem in general terms only. Do not include credentials, API tokens
(`bks_pat_*`), keystore material, personal data, or exploit details that
would put other users at risk in a public issue; a maintainer will follow
up on how to share the details privately.

Please allow time for a fix to be prepared and released before disclosing
a vulnerability publicly.

## Handling Secrets

- Never commit keystores (`.jks`, `.keystore`), base64 keystore dumps,
  API tokens, passwords, or other credentials to this repository.
  Release signing is handled through GitHub Actions secrets.
- Native API tokens are stored on the user's device. Treat any token that
  has been shared, logged, or committed as compromised and revoke it from
  the BANKSAL server.
- Diagnostic logs (`playback.log`) scrub stream URLs; still review logs
  before attaching them to a public issue.
