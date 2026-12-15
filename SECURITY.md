# Security Policy

## Reporting a vulnerability

Please report security issues privately by email to [**support@thintake.com**](mailto:support@thintake.com)  
with the subject `SECURITY: <summary>`. Do not open a public issue for
vulnerabilities, leaked credentials, or authentication bypasses.

Include reproduction steps, affected version/commit, and impact where known.
We aim to acknowledge reports within a few days.

## Supported versions

Only the latest `main` branch is supported with security fixes.

## Secrets

Never commit API keys, tokens, or `.env` files — only placeholder values in
`.env.example`. If a credential is ever committed, it must be treated as
compromised: revoke/rotate it immediately and purge it from history.
