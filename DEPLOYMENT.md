# Production Deployment Guide: J2V Engine, Supertonic TTS & MMS Aligner

This guide provides end-to-end instructions for deploying the **J2V** rendering engine stack to production using **Coolify**, **Dokploy**, or standalone **Docker Compose**.

---

## 1. Stack Architecture & System Topology

The deployment stack consists of three containerized services running on a dedicated internal bridge network (`j2v-network`):

```mermaid
flowchart TD
    subgraph Host / Ingress ["Public Ingress & Reverse Proxy (Coolify / Dokploy Traefik)"]
        Domain["https://video.yourdomain.com:443 (SSL/TLS)"]
    end

    subgraph DockerBridge ["j2v-network (Internal Docker DNS — No Public Host Ports)"]
        Server["j2v-server (internal port 8080)<br/>• Render Queue & MCP Server<br/>• Web Dashboard & Asset Manager"]
        Supertonic["j2v-supertonic (internal port 7788)<br/>• Private Neural TTS Daemon"]
        Aligner["j2v-aligner (internal port 7799)<br/>• Private ONNX Aligner"]
    end

    subgraph Storage ["Persistent Named Volumes"]
        DataVol["j2v-data<br/>• /app/data/artifacts (Rendered MP4s)<br/>• /app/data/assets (Uploaded Media)"]
        HfVol["j2v-hf-cache<br/>• /root/.cache/huggingface (Cached Weights)"]
    end

    Domain -->|Internal Reverse Proxy| Server

    Server -->|"Private TTS (http://supertonic:7788/v1/tts)"| Supertonic
    Server -->|"Private Alignment (http://aligner:7799/align)"| Aligner

    Server --- DataVol
    Supertonic --- HfVol
    Aligner --- HfVol
```

> [!TIP]
> **Zero Host Port Exposure**: The compose stack uses `expose` instead of `ports`. Coolify and Dokploy route domain traffic through Traefik directly to `j2v-server:8080` over the Docker bridge network. No ports are bound to the host interfaces (`0.0.0.0`), preventing port collision with other host services (e.g. Apache, Nginx) and ensuring `supertonic` and `aligner` have **zero public attack surface**.

### Components

1. **`j2v-server` (Port `8080`)**:
   - High-throughput video rendering engine compiled with Google Skia and FFmpeg.
   - Task queue worker pool with automatic concurrency throttling.
   - Built-in Web Dashboard (`/ui`), Model Context Protocol SSE stream (`/mcp`), asset manager (`/api/assets`), and health probe (`/health`).
2. **`supertonic` (Port `7788`)**:
   - Local neural speech synthesis daemon supporting 31 languages (Supertonic 3 model).
   - Zero cloud fees; synthesizes narration directly on CPU/GPU without external network calls.
3. **`aligner` (Port `7799`)**:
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

# Security: Set a secret API key to protect /ui, /mcp, /render, and asset uploads
J2V_API_KEY=your_secure_random_api_key_here

# Retention window for temporary render artifacts (hours)
J2V_TTL_HOURS=24

# Supertonic internal container endpoint
SUPERTONIC_ENDPOINT=http://supertonic:7788/v1/tts

# Forced Aligner mode: "auto" (align when @word: anchors exist) or "off"
J2V_ALIGN_MODE=auto
J2V_ALIGN_ENDPOINT=http://aligner:7799/align

# (Optional) Hugging Face token for higher rate limits on initial download
HF_TOKEN=

# (Optional) Sarvam AI API Key for Indic voice synthesis (Hindi, Tamil, etc.)
SARVAM_API_KEY=
```

### Step 3: Domain & Traefik Routing
1. In the **General** settings of your application, enter your domain under **Domains**:
   ```
   https://video.yourdomain.com
   ```
2. Coolify will automatically configure Traefik to route HTTPS traffic from `https://video.yourdomain.com` directly to internal port `8080` of `j2v-server` and provision a Let's Encrypt SSL certificate.
3. No host ports are opened. Both `supertonic` and `aligner` are purely internal backend microservices on `j2v-network`.

### Step 4: Deploy & Verify
1. Click **Deploy**.
2. Monitor build progress in the Coolify deployment logs.
3. Once all three containers are healthy, open `https://video.yourdomain.com/ui` in your browser.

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
J2V_API_KEY=your_secure_api_key_here
J2V_TTL_HOURS=24
SUPERTONIC_ENDPOINT=http://supertonic:7788/v1/tts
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

# 3. Build and launch all services in detached mode
docker compose up -d --build

# 4. Verify running services and health status
docker compose ps
```

Expected output:
```
NAME             IMAGE                  COMMAND                  SERVICE      STATUS                    PORTS
j2v-server       j2v-server:latest      "/app/j2v-server"        j2v-server   Up (healthy)              8080/tcp
j2v-supertonic   j2v-supertonic:latest  "supertonic serve --…"   supertonic   Up (healthy)              7788/tcp
j2v-aligner      j2v-aligner:latest     "uvicorn server:app …"   aligner      Up (healthy)              7799/tcp
```

---

## 6. Complete Environment Variable Reference

| Variable | Default | Purpose & Description |
| :--- | :--- | :--- |
| **`J2V_HOST`** | `0.0.0.0` | IP interface `j2v-server` binds to inside the container. |
| **`J2V_PORT`** | `8080` | Internal port `j2v-server` listens on. |
| **`J2V_CONCURRENCY`** | `2` | Number of simultaneous rendering workers. Recommended: `1` per 2 CPU cores. |
| **`J2V_API_KEY`** | *(empty)* | Secret key to protect the dashboard, REST API, and MCP tools via `?key=` or `Authorization: Bearer`. |
| **`J2V_TTL_HOURS`** | `24` | Auto-purge retention period for generated videos and temporary frames. |
| **`J2V_ARTIFACTS_DIR`** | `/app/data/artifacts` | Container path for rendered video storage (persisted via `j2v-data`). |
| **`J2V_ASSETS_DIR`** | `/app/data/assets` | Container path for uploaded media assets (persisted via `j2v-data`). |
| **`SUPERTONIC_ENDPOINT`**| `http://supertonic:7788/v1/tts` | Internal URL for Supertonic neural TTS requests. |
| **`SUPERTONIC_TIMEOUT`** | `30000` | Supertonic synthesis HTTP timeout in milliseconds. |
| **`SUPERTONIC_THREADS`** | `4` | CPU inference threads for Supertonic. |
| **`J2V_ALIGN_MODE`** | `auto` | Forced alignment mode: `auto`, `off`, `estimate`, `required`. |
| **`J2V_ALIGN_ENDPOINT`** | `http://aligner:7799/align` | Internal URL for MMS aligner HTTP requests. |
| **`J2V_ALIGN_TIMEOUT`** | `60` | Timeout in seconds for alignment requests. |
| **`ALIGNER_ENABLE_UI`** | `1` | Enables interactive tester GUI on internal port 7799 (`1` = yes, `0` = no). |
| **`ALIGNER_THREADS`** | `4` | CPU inference threads for ONNX Aligner. |
| **`SARVAM_API_KEY`** | *(empty)* | Optional API key for Sarvam AI Indic voice synthesis. |
| **`HF_TOKEN`** | *(empty)* | Optional Hugging Face token for higher rate limits during initial model downloads. |
| **`J2V_OAUTH_CLIENT_ID`** | *(empty)* | Client ID required for OAuth 2.1 MCP authorization (e.g. `gemini-client`). |
| **`J2V_OAUTH_CLIENT_SECRET`** | *(empty)* | Client Secret required for OAuth 2.1 token exchange. |
| **`J2V_OAUTH_TOKEN_TTL_HOURS`** | `24` | Lifetime in hours for issued OAuth access tokens. |
| **`J2V_BASE_URL`** | *(empty)* | Optional public URL override (e.g. `https://video.yourdomain.com`). Inferred automatically if omitted. |
| **`J2V_MEM_LIMIT`** | `4G` | Memory ceiling for J2V server container. |
| **`SUPERTONIC_MEM_LIMIT`**| `4G` | Memory ceiling for Supertonic container. |
| **`ALIGNER_MEM_LIMIT`** | `4G` | Memory ceiling for Aligner container. |

---

## 7. Storage, Persistence & Backups

The stack uses two named Docker volumes:

### 1. `j2v-data`
- Mount path: `/app/data` inside `j2v-server`.
- Subdirectories:
  - `/app/data/artifacts`: Stores rendered `.mp4` and `.webm` videos, diagnostic logs, and frame snapshots.
  - `/app/data/assets`: Stores user-uploaded media files (images, audio, SVGs, 3D models).
- **Backup Command**:
  ```bash
  docker run --rm -v j2v-data:/data -v $(pwd):/backup alpine tar czf /backup/j2v-data-backup.tar.gz /data
  ```

### 2. `j2v-hf-cache`
- Mount path: `/root/.cache/huggingface` inside `supertonic` and `aligner`.
- Stores downloaded model weights and tokenizer vocabularies.
- Prevents re-downloading multi-gigabyte models on container restarts.

---

## 8. Authentication & Security

### Enabling API Key Protection
To secure your instance on public networks, set `J2V_API_KEY`:

```env
J2V_API_KEY=j2v_live_9f83a48e7b1c
```

Once enabled:
1. **Dashboard Access**: Access via `https://video.yourdomain.com/ui?key=j2v_live_9f83a48e7b1c` (or submit key when prompted).
2. **REST Endpoints**: Pass `?key=` query parameter or HTTP header:
   ```bash
   curl -H "Authorization: Bearer j2v_live_9f83a48e7b1c" https://video.yourdomain.com/api/tasks
   ```
3. **MCP Stream**: Connect your AI agent or Claude Desktop using:
   ```json
   {
     "mcpServers": {
       "j2v": {
         "url": "https://video.yourdomain.com/mcp?key=j2v_live_9f83a48e7b1c"
       }
     }
   }
   ```
4. **Health Probe**: The `/health` endpoint remains public and unauthenticated for zero-friction load balancer and Docker healthchecks. It reports both server metrics and the connectivity status of connected speech services (`aligner`, `supertonic`, `sarvam`) with active latency.
5. **Static Assets**: Streamed assets under `/assets/*` remain publicly readable so browser players can embed them without credentials.

### Configuring OAuth 2.1 for Gemini Web, Claude & ChatGPT

For apps that mandate OAuth 2.0 / 2.1 (such as Gemini Web, Google Workspace Extensions, Claude Web, or ChatGPT Actions), J2V provides a built-in standards-compliant OAuth 2.1 Authorization and Resource Server.

#### 1. Configure OAuth Environment Variables
In your `.env` or Coolify / Dokploy environment settings:
```env
# Define the client credentials
J2V_OAUTH_CLIENT_ID=gemini-mcp-client
J2V_OAUTH_CLIENT_SECRET=my_super_secret_oauth_key_123

# (Optional) Protect the consent screen with your server master key
J2V_API_KEY=my_server_master_key
```

#### 2. Fill In Gemini Web Extension / Tool Settings
When configuring the custom tool in Gemini Web:

| Field in Gemini | Value to Enter |
| :--- | :--- |
| **Authentication Type** | `OAuth 2.0` |
| **Client ID** | The value configured in `J2V_OAUTH_CLIENT_ID` (e.g. `gemini-mcp-client`) |
| **Client Secret** | The value configured in `J2V_OAUTH_CLIENT_SECRET` |
| **Authorization URL** | `https://video.yourdomain.com/oauth/authorize` |
| **Token URL** | `https://video.yourdomain.com/oauth/token` |
| **Scope** | `mcp` (or leave default) |

#### 3. How the Authorization Flow Operates
1. Gemini opens an authorization popup to `https://video.yourdomain.com/oauth/authorize`.
2. J2V displays the authorization consent screen displaying the Gemini client ID and requested permissions.
3. If `J2V_API_KEY` is configured on your server, enter your API key to approve (or auto-approves if public).
4. J2V redirects back to Gemini's redirect URI (`https://.../oauth/callback`) with a single-use authorization code.
5. Gemini exchanges the code for a Bearer access token via `POST /oauth/token` and starts controlling J2V over the `/mcp` SSE stream!

---

## 9. Troubleshooting & Operations

### Checking Service Logs
```bash
# View live logs for rendering server
docker compose logs -f j2v-server

# View live logs for Supertonic TTS
docker compose logs -f supertonic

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
