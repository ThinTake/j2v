# Configuring OIDC Login and MCP Authentication (Pocket ID or Any IdP)

J2V Server is an **OAuth 2.1 Resource Server** (RFC 9728). It does **not** run
its own authorization server. All tokens are issued by an external OIDC
identity provider and validated locally against the provider's JWKS.

This guide uses [Pocket ID](https://pocket-id.org) as the example provider
because it is self-hosted, passkey-native, and supports everything MCP clients
need (CIMD public clients, API resources with permissions, JWT access tokens).
The same steps apply to Keycloak, Auth0, Microsoft Entra ID, Authentik, or
Zitadel — provider-specific notes are at the end.

> **What changed:** versions before this migration shipped a built-in
> authorization server (`/oauth/authorize`, `/oauth/token`, `J2V_OAUTH_*`).
> That server has been **removed**. The `/oauth/*` routes now return 404 and
> the `J2V_OAUTH_*` variables are ignored with a startup warning. Follow this
> guide to configure an external provider instead.

---

## 1. How It Works

```
MCP client                j2v-server                        IdP (Pocket ID)
   │  1. POST /mcp (no token)      │                              │
   │──────────────────────────────▶│                              │
   │  401 + WWW-Authenticate:      │                              │
   │  Bearer resource_metadata=... │                              │
   │◀──────────────────────────────│                              │
   │  2. GET /.well-known/oauth-protected-resource                 │
   │──────────────────────────────▶│                              │
   │◀── resource=/mcp, authorization_servers=[issuer] ────────────│
   │  3. OIDC authorize (PKCE) + code exchange                     │
   │─────────────────────────────────────────────────────────────▶│
   │◀── JWT access token, aud=/mcp, scope=mcp... ─────────────────│
   │  4. POST /mcp  Authorization: Bearer <JWT>                    │
   │──────────────────────────────▶│ validates iss / aud / exp /   │
   │                               │ scope against IdP JWKS        │
   │◀────────────── MCP response ──│                              │
```

Two separate planes:

| Plane | Credential | Routes |
|-------|-----------|--------|
| MCP / API clients | `Authorization: Bearer <JWT>` (or API key) | `/mcp` accepts **bearer only** — never cookies. `/api/*` accepts bearer, API key, or session. |
| Browser dashboard | OIDC login → `HttpOnly` session cookie + CSRF header | `/ui` redirects to `/auth/login` when signed out. |

---

## 2. Pocket ID Setup

### 2.1 Deploy Pocket ID

Follow the [Pocket ID installation guide](https://pocket-id.org/docs/setup/installation).
You need:

- A public HTTPS URL for Pocket ID, e.g. `https://id.example.com`
  (passkeys require HTTPS).
- A public HTTPS URL for J2V, e.g. `https://video.example.com`
  (MCP clients must reach both).

### 2.2 Create the J2V API resource

1. Open **Administration → APIs → Add API**.
2. Fill in:

   | Field | Value |
   |-------|-------|
   | Name | `J2V MCP` |
   | API resource | The **exact** MCP URL including `/mcp`, e.g. `https://video.example.com/mcp` |

   Pocket ID normalizes trailing slashes; issued tokens carry the
   slash-less resource in their `aud` claim.

3. Add permissions (API → permissions):

   | Key | Suggested name |
   |-----|----------------|
   | `mcp` | Full access (legacy super-scope) |
   | `mcp:read` | Read-only tools |
   | `mcp:write` | Mutating tools (implies read) |
   | `mcp:admin` | Deletes, job cancellation (implies read + write) |

   Start with just `mcp` for a single-user setup. Add the granular scopes
   when you want least-privilege clients.

### 2.3 Grant access to MCP clients (CIMD)

You do **not** need to create an OIDC client, secret, or access rule per MCP
client. Pocket ID supports
[Client ID Metadata Documents](https://pocket-id.org/docs/guides/client-id-metadata-documents):

1. Open the `J2V MCP` API → **API access** → **Metadata document clients**.
2. Enable **Allow all metadata document clients**.
3. Select the permissions these clients may request (`mcp`, or the granular
   set).
4. Save.

Then allowlist the client metadata URLs in Pocket ID
(**Application Configuration → OIDC**):

- Claude Code: `https://claude.ai/oauth/claude-code-client-metadata`
- Claude Desktop: `https://claude.ai/oauth/mcp-oauth-client-metadata`
- Add other clients' metadata URLs as needed
  (e.g. ChatGPT, Gemini — consult the client's MCP docs).

### 2.4 Create the dashboard OIDC client

The browser dashboard needs a confidential OIDC client:

1. Open **Administration → OIDC Clients → Add client**.
2. Fill in:

   | Field | Value |
   |-------|-------|
   | Name | `J2V Dashboard` |
   | Callback URLs | `https://video.example.com/auth/callback` |
   | Token endpoint auth | `client_secret_basic` |

3. Copy the **client ID** and **client secret**.
4. Restrict to your group (`j2v-users`) under the client's **Access** tab.

### 2.5 Configure j2v-server

```env
# --- Auth mode ---
J2V_AUTH_MODE=oidc
J2V_BASE_URL=https://video.example.com

# --- Resource-server validation (MCP + API) ---
J2V_OIDC_ISSUER=https://id.example.com
J2V_OIDC_AUDIENCE=https://video.example.com/mcp
J2V_OIDC_ALLOWED_ALGS=RS256
J2V_OIDC_CLOCK_SKEW_SECONDS=60
# Optional: require scopes on every token (in addition to per-tool checks)
J2V_OIDC_REQUIRED_SCOPES=
J2V_OIDC_SCOPE_HINT=mcp

# --- Dashboard browser login ---
J2V_OIDC_DASHBOARD_CLIENT_ID=<dashboard client id>
J2V_OIDC_DASHBOARD_CLIENT_SECRET=<dashboard client secret>
J2V_OIDC_DASHBOARD_REDIRECT_URI=https://video.example.com/auth/callback
J2V_SESSION_SECRET=<32+ random characters, stable in production>
J2V_SESSION_TTL_HOURS=8
# Any signed-in IdP user in these groups may view the dashboard...
J2V_DASHBOARD_ALLOWED_GROUPS=j2v-users
# ...only members of these groups may render, cancel, delete, upload.
J2V_DASHBOARD_ADMIN_GROUPS=j2v-admins

# --- Transport ---
J2V_ALLOWED_HOSTS=video.example.com
J2V_ALLOWED_ORIGINS=https://video.example.com

# --- Optional break-glass API key (local CLI, emergencies) ---
J2V_API_KEY=
```

Start the server and verify:

```bash
# Protected-resource metadata (public)
curl https://video.example.com/.well-known/oauth-protected-resource

# MCP without a token -> 401 + discovery challenge
curl -i -X POST https://video.example.com/mcp \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"ping"}'
# HTTP/1.1 401 Unauthorized
# WWW-Authenticate: Bearer resource_metadata="https://video.example.com/.well-known/oauth-protected-resource", ...

# Health stays public
curl https://video.example.com/health
```

### 2.6 Connect a client

**Claude Code:**

```bash
claude mcp add --transport http j2v https://video.example.com/mcp
claude mcp login j2v
```

Sign in through Pocket ID (passkey), approve the requested permissions, then:

```
Add a test render job note: the J2V OAuth demo works.
```

**Claude Desktop:** Settings → Connectors → Add custom connector →
enter `https://video.example.com/mcp` → Connect → sign in.

---

## 3. Scope Model

`mcp` is a super-scope: any token carrying it can call every tool. The
granular scopes restrict per tool:

| Scope | MCP tools | REST |
|-------|-----------|------|
| `mcp:read` | `list_*`, `get_*`, `read_project_file`, `validate_project`, `inspect_timeline`, `get_duration`, `capture_frame`, `preview_svg`, `capture_strip`, docs/nodes/styles, status checks | `GET`, `POST /api/validate`, `POST /api/frame` |
| `mcp:write` | above + `start_render`, `submit_render_job`, `upload_asset`, `create_project`, `write_project_file`, `patch_project_file`, `patch_project` | above + `POST`/`PUT`/`PATCH` |
| `mcp:admin` | above + `cancel_render`, `delete_project`, `delete_project_file` | above + `DELETE`, `POST /api/jobs/{id}/cancel` |

Insufficient scope returns `403` with
`WWW-Authenticate: Bearer error="insufficient_scope", scope="..."` so
clients can request an upgrade (SEP-835 style).

The dashboard is role-based, not scope-based: any allowed user can view;
mutations require membership in `J2V_DASHBOARD_ADMIN_GROUPS`. When that list
is empty, every allowed user is treated as admin (single-team default must be
an explicit choice — set the variable).

---

## 4. Auth Modes and Break-Glass Access

| `J2V_AUTH_MODE` | Behavior |
|-----------------|----------|
| `oidc` | JWT bearer for MCP/API + OIDC dashboard login. |
| `api_key` | Shared secret via `x-api-key` header or `Authorization: Bearer <key>`. Dashboard uses break-glass login (`POST /auth/api-key`). |
| `hybrid` | Both (useful while migrating, or CLI + MCP mixed use). |
| `none` | Everything public. Local development only. |
| `auto` (default) | `oidc`+`api_key` → `hybrid`; only one set → that mode; neither → `none`. |

Notes:

- Query-string keys (`?key=...`) are **no longer accepted**. Use headers.
  The dashboard uses the session cookie, so video previews and downloads
  keep working in the browser without URL keys.
- `J2V_API_KEY` in `oidc`/`hybrid` mode is break-glass: `Authorization:
  Bearer <key>` works on `/mcp` for local CLIs and emergencies. API keys
  grant full access and are compared in constant time.
- `/health` and `/api/services` stay public for load-balancer checks
  (services status only — no job data).
- `/assets/*` is public by default (`J2V_PUBLIC_ASSETS=true`) so players can
  embed media; set to `0` to require auth.
- `/artifacts/*` requires auth by default (`J2V_PUBLIC_ARTIFACTS=false`).

---

## 5. Other Providers

The server is provider-agnostic: it uses OIDC Discovery
(`{issuer}/.well-known/openid-configuration`) plus JWKS validation. Any
provider issuing JWT access tokens with a configurable audience works.

| Provider | Audience setup | Clients | Notes |
|----------|---------------|---------|-------|
| **Keycloak** | Client scope / audience mapper → set `aud` to the MCP URL | DCR or manual | Enforce PKCE S256. Full DCR support. |
| **Auth0** | Create an API whose identifier is the MCP URL | Manual client IDs | DCR support is limited; most clients need manual registration. |
| **Entra ID** | Expose an API scope; `aud` is `api://<app-id>` — set `J2V_OIDC_AUDIENCE` to that value | Manual | No DCR. Tokens use `scp` instead of `scope` (supported). |
| **Authentik / Zitadel** | Provider-specific audience/API config | Check DCR support per version | Tested pattern identical: discovery URL + audience. |
| **Google** | — | — | **Not suitable** as the MCP resource AS: Google access tokens are opaque and not audience-bound to your API. |

### Strict RFC 8707

By default the server accepts **only** tokens whose `aud` contains the exact
`J2V_OIDC_AUDIENCE` value. There is intentionally no client-ID fallback.

A client that does not send the `resource` parameter (RFC 8707) during
authorization receives a token with `aud` = its own client ID, which is
rejected with `401 invalid_token`. Such clients must either be updated to
send `resource`, be allow-listed below, or use the API-key bearer as
break-glass. Claude Code/Desktop send `resource` correctly and work with
strict validation.

### Gemini Web (Google Connected Apps Platform)

Gemini follows Google's [OAuth 2.1 guide](https://developers.google.com/connected-apps/mcp/oauth)
and [MCP flow](https://developers.google.com/connected-apps/mcp/mcp-flow)
(verified against the live server; Gemini identifies with `User-Agent: Google`).
What Gemini requires and how this server matches it:

| Gemini requirement | Status |
|---|---|
| PRM discovery (`/.well-known/oauth-protected-resource`) | ✅ served |
| AS discovery, first `/.well-known/oauth-authorization-server`, then `openid-configuration` | ✅ Pocket ID serves both with HTTP 200 |
| `authorization_endpoint`, `token_endpoint`, `response_types_supported: ["code"]` | ✅ present |
| PKCE S256 on authorize + `code_verifier` on token exchange | ✅ Pocket ID supports S256 |
| Redirect URIs under `oauth-redirect.googleusercontent.com` (`/r/*`, `/a/*`, plus `-sandbox`/`-test` variants) | ⚠️ **you must register these** in the Pocket ID client's callback URLs (wildcards supported) |
| `registration_endpoint` (DCR, RFC 7591) in discovery JSON | ❌ Pocket ID has none (manual Client ID + Secret in Gemini is the documented alternative; if Gemini still refuses before showing login, this is why) |
| Token `aud` = MCP resource (RFC 8707 `resource` param — **not mentioned** in Google's authorize flow) | ⚠️ Gemini tokens carry `aud` = its client ID → set `J2V_OIDC_ADDITIONAL_AUDIENCES=<gemini-client-id>` |
| Token scopes | ⚠️ Gemini requests console-configured OIDC scopes (`openid`, `profile`, `email`), never API permissions → its tokens are scopeless |

Because of the last two rows, tokens arriving on a legacy additional audience
with **empty scopes** skip scope enforcement (signature, issuer, expiry and
subject are still verified; any scopes present are enforced normally). This
is the only way a client that cannot request API permissions can work, and
it is active solely for explicitly allow-listed client IDs:

```env
J2V_OIDC_ADDITIONAL_AUDIENCES=64fa0743-cba5-439f-81bf-2755a7d442cd
```

Pocket ID checklist for the Gemini OIDC client (Administration → OIDC Clients):
- **Callbacks**: register `https://oauth-redirect.googleusercontent.com/*`
  (plus `-sandbox`/`-test` variants if used), otherwise Pocket ID refuses
  the login.
- If you ever pasted the client secret into a chat or log, **rotate it**
  (Credentials tab) — it is a password-equivalent secret.

If Gemini never shows the Pocket ID login screen, work through this order:
1. Confirm the callback patterns above are registered on the Pocket ID client.
2. Remove and re-add the server in Gemini (clears cached discovery).
3. Check Pocket ID's container logs during a retry (`invalid redirect_uri`
   prints the exact URI to register).
4. If it still stops before login with manual credentials configured, Gemini
   is hard-requiring `registration_endpoint` — Pocket ID cannot provide one.
   Use Keycloak (supports RFC 7591 DCR) as the IdP for Gemini, or the n8n
   proxy pattern, until Google relaxes this.

To see the exact server-side reason for a Gemini failure, run the server with
`RUST_LOG=j2v_server=debug` — auth failures are logged with the reason
(`invalid_token: ...`, `insufficient scope, requires: ...`) without ever
logging token material.

### Opaque access tokens

If your provider issues opaque (non-JWT) access tokens, configure RFC 7662
introspection:

```env
J2V_OIDC_INTROSPECTION_URL=https://id.example.com/introspect
J2V_OIDC_INTROSPECTION_CLIENT_ID=...
J2V_OIDC_INTROSPECTION_CLIENT_SECRET=...
```

JWTs always go through JWKS validation; opaque tokens go through
introspection. Both paths enforce audience and scopes.

---

## 6. Troubleshooting

| Symptom | Likely cause | Fix |
|---------|--------------|-----|
| `401 invalid_token` on `/mcp` | No/wrong/expired token, or `aud` mismatch | Check the token's `aud` equals the MCP URL (`J2V_OIDC_AUDIENCE`). Clients must send `resource=<mcp url>`. |
| `403 insufficient_scope` | Token lacks the tool's scope | Request the missing scope at the IdP; grant it in Pocket ID API access. |
| `503` on `/mcp` | IdP/JWKS unreachable | Server cannot verify signatures. Check `J2V_OIDC_ISSUER`, network, JWKS URI. Distinct from invalid tokens by design. |
| `/auth/login` → 503 | OIDC discovery failed | Same as above; dashboard login needs the IdP reachable. |
| Dashboard redirects to login in a loop | Session cookie blocked (`Secure` on HTTP) | `Secure` is set only when `J2V_BASE_URL` starts with `https://`. Use HTTPS or a loopback issuer with matching scheme. |
| `403` on dashboard mutations | Viewer role | Add the user to `J2V_DASHBOARD_ADMIN_GROUPS`. |
| Old Gemini OAuth config stopped working | Built-in AS removed | Migrate to Pocket ID per this guide, or use `J2V_API_KEY` bearer. |
| MCP client can't discover the AS | Metadata URL wrong | `WWW-Authenticate` points at `{base}/.well-known/oauth-protected-resource`. Verify `J2V_BASE_URL` is the public URL. |

## 7. Reference

- [Pocket ID: APIs and permissions](https://pocket-id.org/docs/guides/apis)
- [Pocket ID: Client ID metadata documents](https://pocket-id.org/docs/guides/client-id-metadata-documents)
- [Pocket ID: Scopes and claims](https://pocket-id.org/docs/guides/scopes-and-claims)
- [MCP Authorization specification](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/)
- [RFC 9728: Protected Resource Metadata](https://datatracker.ietf.org/doc/html/rfc9728)
- [RFC 8707: Resource Indicators](https://datatracker.ietf.org/doc/html/rfc8707)
