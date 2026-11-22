# Production Deployment Guide: J2V Engine, Supertonic / Kokoro TTS & MMS Aligner

This guide provides end-to-end instructions for deploying the **J2V** rendering engine stack to production using **Coolify**, **Dokploy**, or standalone **Docker Compose**.

---

## 1. Stack Architecture & System Topology

The deployment stack consists of modular containerized services running on a dedicated internal bridge network (`j2v-network`). Using **Docker Compose profiles**, you can run either **Supertonic 3**, **Kokoro TTS**, or both speech synthesis backends alongside the core rendering server and aligner:

```mermaid
flowchart TD
    subgraph Host / Ingress ["Public Ingress & Reverse Proxy (Coolify / Dokploy Traefik)"]
        Domain["https://video.yourdomain.com:443 (SSL/TLS)"]
    end

    subgraph DockerBridge ["j2v-network (Internal Docker DNS — No Public Host Ports)"]
        Server["j2v-server (internal port 8080)<br/>• Render Queue & MCP Server<br/>• Web Dashboard & Asset Manager"]
        Supertonic["j2v-supertonic (internal port 7788)<br/>• Profile: supertonic<br/>• Private Neural TTS (31 languages)"]
        Kokoro["j2v-kokoro (internal port 8880)<br/>• Profile: kokoro<br/>• Fast Neural TTS (OpenAI-compatible)"]
        Aligner["j2v-aligner (internal port 7799)<br/>• Always active<br/>• Private ONNX Forced Aligner"]
    end

    subgraph Storage ["Persistent Named Volumes"]
        DataVol["j2v-data<br/>• /app/data/artifacts (Rendered MP4s)<br/>• /app/data/assets (Uploaded Media)<br/>• /app/data/projects (Project Workspaces)"]
        HfVol["j2v-hf-cache<br/>• /root/.cache/huggingface (Cached Weights)"]
    end

    Domain -->|Internal Reverse Proxy| Server

    Server -.->|"Profile: supertonic (http://supertonic:7788/v1)"| Supertonic
    Server -.->|"Profile: kokoro (http://kokoro:8880/v1)"| Kokoro
    Server -->|"Private Alignment (http://aligner:7799/align)"| Aligner

    Server --- DataVol
    Supertonic --- HfVol
    Kokoro --- HfVol
    Aligner --- HfVol
```

> [!TIP]
> **Zero Host Port Exposure**: The compose stack uses `expose` instead of `ports`. Coolify and Dokploy route domain traffic through Traefik directly to `j2v-server:8080` over the Docker bridge network. No ports are bound to the host interfaces (`0.0.0.0`), preventing port collision with other host services (e.g. Apache, Nginx) and ensuring `supertonic`, `kokoro`, and `aligner` have **zero public attack surface**.

### Components

1. **`j2v-server` (Port `8080`)**:
   - High-throughput video rendering engine compiled with Google Skia and FFmpeg.
   - Task queue worker pool with automatic concurrency throttling.
   - Built-in Web Dashboard (`/ui`), Model Context Protocol SSE stream (`/mcp`), asset manager (`/api/assets`), and health probe (`/health`).
2. **`supertonic` (Port `7788`, profile `supertonic` / `all`)**:
   - Local neural speech synthesis daemon supporting 31 languages (Supertonic 3 model).
   - Zero cloud fees; synthesizes narration directly on CPU/GPU without external network calls.
3. **`kokoro` (Port `8880`, profile `kokoro` / `all`)**:
   - Fast, lightweight neural speech synthesis engine based on [Kokoro-FastAPI](https://github.com/remsky/Kokoro-FastAPI) (ONNX CPU).
   - Provides an OpenAI-compatible `/v1/audio/speech` endpoint and `/health` probe with sub-second synthesis latency.
4. **`aligner` (Port `7799`, unprofiled / always active)**:
   - Sub-millisecond speech-to-text token alignment using ONNX Runtime with Meta MMS-300m.
   - Automatically synchronizes visual text, captions, and code highlights to exact speech timestamps via `@word:` timeline anchors.
   - Includes interactive HTML testing GUI at `http://<host>:7799/`.

---

## 2. Hardware & System Prerequisites

- **OS**: Linux (Debian 12, Ubuntu 22.04/24.04 recommended), macOS, or Windows with Docker Desktop.
- **Docker**: Docker Engine 24+ with Compose v2 (`docker compose version`).
- **Recommended Hardware**:
  - **Minimal (Testing/Low Load)**: 2 CPU cores, 4 GB RAM, 20 GB SSD.
  - **Recommended (Production/Concurrent Renders)**: 4–8 CPU cores, 8–16 GB RAM, 50+ GB NVMe SSD.
- **Network Ingress**: A public IP with ports `80`/`443` open for Coolify/Dokploy reverse proxy.

---

## 3. Deploying on Coolify (v4)

[Coolify](https://coolify.io) is an open-source, self-hosted PaaS with automated SSL and Traefik routing.

### Step 1: Create Application in Coolify
1. Log in to your Coolify dashboard.
2. Navigate to **Projects** → select your project & environment → click **+ New Resource**.
3. Select **Docker Compose**.
4. Choose **Public Repository** or **Private Repository (GitHub App)** and enter:
   - **Repository URL**: `https://github.com/hardik-choudhary/j2v-rust`
   - **Branch**: `main`
   - **Build Pack**: `Docker Compose`

### Step 2: Configure Environment Variables
Coolify automatically parses [`.env.example`](file:///C:REPO_ROOT/orca/j2v-rust/.env.example) and populates the **Environment Variables** tab. Configure the following:

```env
# Maximum concurrent video renders (match CPU cores: e.g. 2 for 4-core VPS)
J2V_CONCURRENCY=2

# Auth: OIDC (recommended) or API key. See section 8 and
# docs/how-to/configure-oidc-pocket-id.md. Minimal example:
J2V_AUTH_MODE=oidc
J2V_BASE_URL=https://video.yourdomain.com
J2V_OIDC_ISSUER=https://id.example.com
J2V_OIDC_AUDIENCE=https://video.yourdomain.com/mcp
# ...plus dashboard client, groups, and J2V_SESSION_SECRET.

# Break-glass API key for local CLI/emergency access (optional)
J2V_API_KEY=your_secure_random_api_key_here

# Retention window for temporary render artifacts (hours)
J2V_TTL_HOURS=24

# Active Docker Compose profile: "supertonic", "kokoro", or "all"
COMPOSE_PROFILES=supertonic

# Supertonic internal container base URL (OpenAI-compatible; J2V posts to /audio/speech)
SUPERTONIC_ENDPOINT=http://supertonic:7788/v1
SUPERTONIC_TIMEOUT=120000

# Kokoro internal container base URL (OpenAI-compatible)
KOKORO_ENDPOINT=http://kokoro:8880/v1
KOKORO_TIMEOUT=120000

# Forced Aligner mode: "auto" (align when @word: anchors exist) or "off"
J2V_ALIGN_MODE=auto
J2V_ALIGN_ENDPOINT=http://aligner:7799/align

# (Optional) Hugging Face token for higher rate limits on initial download
HF_TOKEN=

# (Optional) Sarvam AI API Key for Indic voice synthesis (Hindi, Tamil, etc.)
SARVAM_API_KEY=
```

> [!NOTE]
> **Selecting TTS Services with `COMPOSE_PROFILES`**:
> In PaaS platforms like Coolify and Dokploy, define `COMPOSE_PROFILES` in the environment tab:
> - `COMPOSE_PROFILES=supertonic`: Runs `j2v-server`, `aligner`, and `supertonic` (default).
> - `COMPOSE_PROFILES=kokoro`: Runs `j2v-server`, `aligner`, and `kokoro`.
> - `COMPOSE_PROFILES=all`: Runs `j2v-server`, `aligner`, `supertonic`, and `kokoro`.
>
> In `docker-compose.yml`, both `supertonic` and `kokoro` have `required: false` under `j2v-server.depends_on`, allowing single-profile startups without startup blockers or healthcheck failures.

### Step 3: Domain & Traefik Routing
1. In the **General** settings of your application, enter your domain under **Domains**:
   ```
   https://video.yourdomain.com
   ```
2. Coolify will automatically configure Traefik to route HTTPS traffic from `https://video.yourdomain.com` directly to internal port `8080` of `j2v-server` and provision a Let's Encrypt SSL certificate.
3. No host ports are opened. Backend microservices (`supertonic`, `kokoro`, `aligner`) remain strictly internal on `j2v-network`.

### Step 4: Deploy & Verify
1. Click **Deploy**.
2. Monitor build progress in the Coolify deployment logs.
3. Once the active containers are healthy, open `https://video.yourdomain.com/ui` in your browser.

---

## 4. Deploying on Dokploy

[Dokploy](https://dokploy.com) is an open-source alternative to Heroku/Coolify built on Traefik.

### Step 1: Create Compose Application
1. In the Dokploy dashboard, navigate to **Applications** → click **Create Application**.
2. Select **Compose**.
3. Under **Provider**, select **Git** and supply:
   - **Repository**: `https://github.com/hardik-choudhary/j2v-rust`
   - **Branch**: `main`
   - **Compose Path**: `docker-compose.yml`

### Step 2: Set Environment Variables
Navigate to the **Environment** tab in Dokploy and paste your configuration (refer to [`.env.example`](file:///C:REPO_ROOT/orca/j2v-rust/.env.example)):

```env
J2V_CONCURRENCY=2
J2V_AUTH_MODE=oidc
J2V_BASE_URL=https://video.yourdomain.com
J2V_OIDC_ISSUER=https://id.example.com
J2V_OIDC_AUDIENCE=https://video.yourdomain.com/mcp
# + dashboard client, groups, J2V_SESSION_SECRET (see section 8)
J2V_API_KEY=your_secure_api_key_here
J2V_TTL_HOURS=24
COMPOSE_PROFILES=supertonic
SUPERTONIC_ENDPOINT=http://supertonic:7788/v1
SUPERTONIC_TIMEOUT=120000
KOKORO_ENDPOINT=http://kokoro:8880/v1
KOKORO_TIMEOUT=120000
J2V_ALIGN_MODE=auto
J2V_ALIGN_ENDPOINT=http://aligner:7799/align
```

### Step 3: Configure Domains
1. In the **Domains** tab, click **Add Domain**.
2. **Domain**: `video.yourdomain.com`
3. **Service**: Select `j2v-server`.
4. **Port**: `8080`
5. Enable **Certificate (Let's Encrypt)**.

### Step 4: Deploy
Click **Deploy**. Dokploy pulls the repositories, builds the containers, creates the `j2v-data` and `hf-cache` volumes, and activates Traefik SSL routing.

---

## 5. Standalone Docker Compose Deployment (Ubuntu / Debian VPS)

For a raw VPS or bare-metal server without a PaaS dashboard:

```bash
# 1. Clone repository
git clone https://github.com/hardik-choudhary/j2v-rust.git
cd j2v-rust

# 2. Copy and customize environment file
cp .env.example .env
nano .env

# (Optional for local testing without reverse proxy)
# If you are not using Coolify/Dokploy/Traefik and want to access j2v-server directly on localhost:
# Add `ports: ["8080:8080"]` under j2v-server in docker-compose.yml
```

### Running with a Specific Service Profile

The stack uses Docker Compose profiles (`--profile`) so you only run the TTS engine you need:

```bash
# Option A: Run with Supertonic 3 (Default, 31 languages)
docker compose --profile supertonic up -d --build

# Option B: Run with Kokoro TTS (Fast, lightweight English & multilingual)
docker compose --profile kokoro up -d --build

# Option C: Run with BOTH TTS engines simultaneously
docker compose --profile all up -d --build
```

You can also set `COMPOSE_PROFILES=kokoro` or `COMPOSE_PROFILES=supertonic` in `.env` so you don't need to specify `--profile` on each command (`docker compose up -d`).

### Running Standalone Helper Services (`services/`)

If you run `j2v` locally via CLI and only want Docker for backend TTS / aligner services:

```bash
# Run Supertonic + Aligner
docker compose -f services/docker-compose.yaml --profile supertonic up -d

# Run Kokoro + Aligner
docker compose -f services/docker-compose.yaml --profile kokoro up -d

# Run Kokoro TTS alone
docker compose -f services/kokoro/docker-compose.yml up -d
```

### Checking Status

```bash
# Verify running services and health status
docker compose ps
```

Expected output (when running `--profile supertonic`):
```
NAME             IMAGE                  COMMAND                  SERVICE      STATUS                    PORTS
j2v-server       j2v-server:latest      "/app/j2v-server"        j2v-server   Up (healthy)              8080/tcp
j2v-supertonic   j2v-supertonic:latest  "supertonic serve --…"   supertonic   Up (healthy)              7788/tcp
j2v-aligner      j2v-aligner:latest     "uvicorn server:app …"   aligner      Up (healthy)              7799/tcp
```

Expected output (when running `--profile kokoro`):
```
NAME             IMAGE                                   COMMAND                  SERVICE      STATUS                    PORTS
j2v-server       j2v-server:latest                       "/app/j2v-server"        j2v-server   Up (healthy)              8080/tcp
j2v-kokoro       ghcr.io/remsky/kokoro-fastapi-cpu:latest "python main.py …"      kokoro       Up (healthy)              8880/tcp
j2v-aligner      j2v-aligner:latest                      "uvicorn server:app …"   aligner      Up (healthy)              7799/tcp
```

---

## 6. Complete Environment Variable Reference

| Variable | Default | Purpose & Description |
| :--- | :--- | :--- |
| **`J2V_HOST`** | `0.0.0.0` | IP interface `j2v-server` binds to inside the container. |
| **`J2V_PORT`** | `8080` | Internal port `j2v-server` listens on. |
| **`J2V_CONCURRENCY`** | `2` | Number of simultaneous rendering workers. Recommended: `1` per 2 CPU cores. |
| **`J2V_API_KEY`** | *(empty)* | Break-glass shared secret for local CLI/emergencies. Sent via `x-api-key` header or `Authorization: Bearer <key>` (never `?key=`). Grants full access. |
| **`J2V_AUTH_MODE`** | `auto` | `auto` \| `none` \| `api_key` \| `oidc` \| `hybrid`. `auto` enables OIDC when `J2V_OIDC_ISSUER` is set, API-key mode when only `J2V_API_KEY` is set. |
| **`J2V_OIDC_ISSUER`** | *(empty)* | OIDC issuer URL, e.g. `https://id.example.com`. Required in `oidc`/`hybrid` mode. |
| **`J2V_OIDC_AUDIENCE`** | `{J2V_BASE_URL}/mcp` | MCP resource URL that must appear in token `aud` (strict RFC 8707). Set to your Pocket ID API resource. |
| **`J2V_OIDC_JWKS_URI`** | *(discovery)* | Explicit JWKS URI override (Pocket ID: `https://<issuer>/.well-known/jwks.json`). |
| **`J2V_OIDC_ALLOWED_ALGS`** | `RS256` | Allowed JWT signing algorithms (asymmetric only). |
| **`J2V_OIDC_REQUIRED_SCOPES`** | *(empty)* | Extra scopes every token must carry (per-tool scopes always enforced). |
| **`J2V_OIDC_ADDITIONAL_AUDIENCES`** | *(empty)* | Opt-in legacy client IDs accepted as token audience (e.g. Gemini Web, which can't send RFC 8707 `resource`). Empty = strict. |
| **`J2V_OIDC_DASHBOARD_CLIENT_ID`** | *(empty)* | OIDC client ID for dashboard browser login. |
| **`J2V_OIDC_DASHBOARD_CLIENT_SECRET`** | *(empty)* | OIDC client secret for dashboard login. |
| **`J2V_OIDC_DASHBOARD_REDIRECT_URI`** | `{J2V_BASE_URL}/auth/callback` | Registered callback URL for dashboard login. |
| **`J2V_DASHBOARD_ALLOWED_GROUPS`** | *(empty)* | IdP groups allowed to view the dashboard (empty = any authenticated user). |
| **`J2V_DASHBOARD_ADMIN_GROUPS`** | *(empty)* | IdP groups allowed to render/cancel/delete/upload. Empty = every allowed user is admin. |
| **`J2V_SESSION_SECRET`** | *(ephemeral)* | HMAC secret for dashboard sessions (min 32 chars). Set a stable value in production. |
| **`J2V_SESSION_TTL_HOURS`** | `8` | Dashboard session lifetime. |
| **`J2V_ALLOWED_HOSTS`** | *(base host)* | Extra allowed Host values for the MCP transport. |
| **`J2V_ALLOWED_ORIGINS`** | *(empty)* | Allowed browser Origin values (CORS + MCP transport). |
| **`J2V_PUBLIC_ASSETS`** | `true` | Serve `/assets/*` without authentication. |
| **`J2V_PUBLIC_ARTIFACTS`** | `false` | Serve `/artifacts/*` without authentication (not recommended). |
| **`J2V_ENABLE_FILE_TOOLS`** | `false` | Enable workspace file editing/patching MCP tools (`patch_project`, `write_project_file`, `batch_write_project_files`, `patch_project_file`, `delete_project_file`, `read_project_file`). Disabled by default for coding agents; set `true` for remote agents. |
| **`J2V_TTL_HOURS`** | `24` | Auto-purge retention period for generated videos and temporary frames. |
| **`J2V_ARTIFACTS_DIR`** | `/app/data/artifacts` | Container path for rendered video storage (persisted via `j2v-data`). |
| **`J2V_ASSETS_DIR`** | `/app/data/assets` | Container path for uploaded media assets (persisted via `j2v-data`). |
| **`J2V_PROJECTS_DIR`** | `/app/data/projects` | Container path for project workspaces (persisted via `j2v-data`). Must live on the data volume, otherwise project files land in the container's writable layer and are lost on recreate. |
| **`COMPOSE_PROFILES`** | `supertonic` | Active Docker Compose profile: `supertonic`, `kokoro`, or `all`. Controls which TTS backend is spawned. |
| **`SUPERTONIC_ENDPOINT`**| `http://supertonic:7788/v1` | Internal base URL for Supertonic neural TTS requests (OpenAI-compatible; J2V posts to `/audio/speech`). |
| **`SUPERTONIC_TIMEOUT`** | `120000` | Supertonic synthesis HTTP timeout in milliseconds. |
| **`SUPERTONIC_THREADS`** | `4` | CPU inference threads for Supertonic. |
| **`KOKORO_ENDPOINT`** | `http://kokoro:8880/v1` | Internal base URL for Kokoro neural TTS requests (OpenAI-compatible; J2V posts to `/audio/speech`). |
| **`KOKORO_TIMEOUT`** | `120000` | Kokoro synthesis HTTP timeout in milliseconds. |
| **`KOKORO_THREADS`** | `4` | CPU inference threads for Kokoro ONNX runtime. |
| **`J2V_ALIGN_MODE`** | `auto` | Forced alignment mode: `auto`, `off`, `estimate`, `required`. |
| **`J2V_ALIGN_ENDPOINT`** | `http://aligner:7799/align` | Internal URL for MMS aligner HTTP requests. |
| **`J2V_ALIGN_TIMEOUT`** | `60` | Timeout in seconds for alignment requests. |
| **`ALIGNER_ENABLE_UI`** | `1` | Enables interactive tester GUI on internal port 7799 (`1` = yes, `0` = no). |
| **`ALIGNER_THREADS`** | `4` | CPU inference threads for ONNX Aligner. |
| **`SARVAM_API_KEY`** | *(empty)* | Optional API key for Sarvam AI Indic voice synthesis. |
| **`HF_TOKEN`** | *(empty)* | Optional Hugging Face token for higher rate limits during initial model downloads. |
| **`J2V_BASE_URL`** | *(empty)* | **Required in oidc/hybrid mode.** Canonical public URL (e.g. `https://video.yourdomain.com`) for metadata, login redirects, and cookies. |
| **`J2V_MEM_LIMIT`** | `4G` | Memory ceiling for J2V server container. |
| **`SUPERTONIC_MEM_LIMIT`**| `4G` | Memory ceiling for Supertonic container. |
| **`KOKORO_MEM_LIMIT`** | `4G` | Memory ceiling for Kokoro container. |
| **`ALIGNER_MEM_LIMIT`** | `4G` | Memory ceiling for Aligner container. |

---

## 7. Storage, Persistence & Backups

The stack uses two named Docker volumes:

### 1. `j2v-data`
- Mount path: `/app/data` inside `j2v-server`.
- Subdirectories:
  - `/app/data/artifacts`: Stores rendered `.mp4` and `.webm` videos, diagnostic logs, and frame snapshots.
  - `/app/data/assets`: Stores user-uploaded media files (images, audio, SVGs, 3D models).
  - `/app/data/projects`: Stores project workspaces (all uploaded/edited project files).
- **Backup Command**:
  ```bash
  docker run --rm -v j2v-data:/data -v $(pwd):/backup alpine tar czf /backup/j2v-data-backup.tar.gz /data
  ```

> [!IMPORTANT]
> **Upgrading from a release that predates `J2V_PROJECTS_DIR`**
> Older images kept project workspaces at `/data/projects` (relative to the
> image `WORKDIR /data`), which Docker backs with an *anonymous* volume rather
> than `j2v-data`. Upgrade steps:
>
> ```bash
> # 1. Back up the named volume AND the legacy anonymous volume.
> docker run --rm -v j2v-data:/data -v $(pwd):/backup \
>   alpine tar czf /backup/j2v-data-backup.tar.gz /data
> docker run --rm --volumes-from j2v-server -v $(pwd):/backup \
>   alpine tar czf /backup/j2v-legacy-projects.tar.gz /data/projects
>
> # 2. Copy legacy projects into the named volume (old container still running).
> docker run --rm --volumes-from j2v-server -v j2v-data:/to \
>   alpine sh -c 'mkdir -p /to/projects && cp -a /data/projects/. /to/projects/'
>
> # 3. Deploy the new image/stack, then verify.
> docker exec j2v-server ls /app/data/projects
> ```
>
> Without step 2 the projects still exist on disk, but the new server looks in
> `/app/data/projects` and will show an empty project list.

### 2. `j2v-hf-cache`
- Mount path: `/root/.cache/huggingface` inside `supertonic` and `aligner`.
- Stores downloaded model weights and tokenizer vocabularies.
- Prevents re-downloading multi-gigabyte models on container restarts.

---

## 8. Authentication & Security

J2V Server is an **OAuth 2.1 Resource Server**: it validates JWT access tokens
from your OIDC identity provider (Pocket ID, Keycloak, Auth0, ...) and never
issues tokens itself. The old built-in `/oauth/*` authorization server has
been removed. Full setup guide:
[`docs/how-to/configure-oidc-pocket-id.md`](docs/how-to/configure-oidc-pocket-id.md).

### Recommended: OIDC via Pocket ID

```env
J2V_AUTH_MODE=oidc
J2V_BASE_URL=https://video.yourdomain.com
J2V_OIDC_ISSUER=https://id.example.com
J2V_OIDC_AUDIENCE=https://video.yourdomain.com/mcp
J2V_OIDC_DASHBOARD_CLIENT_ID=j2v-dashboard
J2V_OIDC_DASHBOARD_CLIENT_SECRET=...
J2V_DASHBOARD_ALLOWED_GROUPS=j2v-users
J2V_DASHBOARD_ADMIN_GROUPS=j2v-admins
J2V_SESSION_SECRET=<32+ random characters>
```

1. **MCP clients** (Claude Code/Desktop): connect to
   `https://video.yourdomain.com/mcp`. The server answers unauthenticated
   requests with `401` + `WWW-Authenticate: Bearer
   resource_metadata="..."`, the client completes the OIDC flow at your IdP,
   and calls tools with `Authorization: Bearer <JWT>`.
2. **Dashboard**: open `https://video.yourdomain.com/ui`, sign in with your
   passkey/SSO. Viewers can monitor; only admin-group members can
   render, cancel, delete, or upload.
3. **MCP Stream (API key break-glass)**: local CLIs and emergencies can use
   the shared secret — via header, never query string:
   ```json
   {
     "mcpServers": {
       "j2v": {
         "url": "https://video.yourdomain.com/mcp",
         "headers": { "Authorization": "Bearer j2v_live_9f83a48e7b1c" }
       }
     }
   }
   ```
4. **Health Probe**: `/health` and `/api/services` remain public for
   load-balancer and Docker healthchecks (service status only, no job data).
5. **Static Assets**: `/assets/*` remains publicly readable by default
   (`J2V_PUBLIC_ASSETS=true`) so players can embed media. `/artifacts/*`
   requires authentication by default.

> Query-string keys (`?key=...`) are no longer accepted. The dashboard uses
> an `HttpOnly` session cookie, so previews and downloads work without URL
> keys.

### Migrating from the built-in OAuth server

If you previously configured `J2V_OAUTH_CLIENT_ID/SECRET` and pointed a
client at `/oauth/authorize` + `/oauth/token`:

1. Deploy Pocket ID (or your IdP) and create the API resource + permissions
   per the guide above.
2. Point MCP clients at `https://video.yourdomain.com/mcp` and complete the
   IdP login once — no client secret needed for CIMD clients (Claude).
3. Remove `J2V_OAUTH_*` from your environment (they are ignored with a
   startup warning). Clients using Gemini Web's manual OAuth fields should
   switch to the API-key bearer header until Gemini supports RFC 8707
   `resource` indicators.

---

## 9. Troubleshooting & Operations

### Checking Service Logs
```bash
# View live logs for rendering server
docker compose logs -f j2v-server

# View live logs for Supertonic TTS (when using --profile supertonic)
docker compose logs -f supertonic

# View live logs for Kokoro TTS (when using --profile kokoro)
docker compose logs -f kokoro

# View live logs for Forced Aligner
docker compose logs -f aligner
```

### Port Isolation
Because the compose configuration uses `expose` instead of binding ports to host interfaces (`ports:`), port collisions with existing host services (such as WordPress, Nginx, or Apache) are completely prevented. Coolify and Dokploy's Traefik proxy routes domain traffic directly to the container's private IP on port `8080`.

### Verifying Service Connectivity
Run these checks inside the `j2v-server` container to verify private network routing:

```bash
# Check Supertonic connectivity from J2V server
docker compose exec j2v-server curl -s http://supertonic:7788/docs | head -n 5

# Check Kokoro connectivity and health from J2V server
docker compose exec j2v-server curl -s http://kokoro:8880/health

# Quick synthesis test from Kokoro
docker compose exec j2v-server curl -s http://kokoro:8880/v1/audio/speech \
  -H "Content-Type: application/json" \
  -d '{"model":"kokoro","input":"Hello from Kokoro TTS","voice":"af_bella"}' \
  -o /tmp/kokoro-test.wav

# Check Aligner connectivity from J2V server
docker compose exec j2v-server curl -s http://aligner:7799/health
# Expected: {"ok":true,"model":"onnx-community/mms-300m-1130-forced-aligner-ONNX","ui_enabled":true}
```

### Restarting or Upgrading
```bash
# Pull latest code
git pull origin main

# Rebuild containers and restart with minimal downtime
docker compose up -d --build
```
