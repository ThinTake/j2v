# How-To: Deploy J2V with Docker, Coolify & Dokploy

This guide explains how to deploy the production **J2V** video rendering engine, the **Supertonic 3** multilingual neural TTS daemon, and the **MMS Forced Aligner** using Coolify, Dokploy, or Docker Compose.

---

## Architecture Overview

The multi-container deployment connects three services over an internal Docker bridge network (`j2v-network`):

```mermaid
flowchart TD
    subgraph Host / Ingress
        PublicDomain["https://video.yourdomain.com:443"]
    end

    subgraph Internal Docker Network ["j2v-network"]
        Server["j2v-server:8080<br/>(Render Queue, MCP SSE, REST API, Web UI)"]
        Supertonic["j2v-supertonic:7788<br/>(Neural Multilingual TTS Daemon)"]
        Aligner["j2v-aligner:7799<br/>(ONNX MMS-300m Forced Aligner)"]
    end

    subgraph Volumes ["Persistent Storage"]
        DataVol["j2v-data<br/>• /app/data/artifacts (Rendered Videos)<br/>• /app/data/assets (Uploaded Media)"]
        HfVol["j2v-hf-cache<br/>• /root/.cache/huggingface (Cached Weights)"]
    end

    PublicDomain -->|Reverse Proxy Port 8080| Server
    Server -->|"TTS (http://supertonic:7788/v1 + /audio/speech)"| Supertonic
    Server -->|"Word Alignment (http://aligner:7799/align)"| Aligner
    Server --- DataVol
    Supertonic --- HfVol
    Aligner --- HfVol
```

---

## 1. Quickstart: Coolify Deployment

1. **Create Resource**: In Coolify, click **+ New Resource** → **Docker Compose**.
2. **Repository**: Link `https://github.com/hardik-choudhary/j2v-rust` (branch: `main`).
3. **Environment**: Coolify parses `.env.example` automatically. Set:
   - `J2V_API_KEY`: *(Optional)* Break-glass shared secret for local/emergency access (`x-api-key` header or `Bearer`). Primary auth is OIDC — see `docs/how-to/configure-oidc-pocket-id.md`.
   - `J2V_CONCURRENCY`: Number of concurrent renders (e.g. `2`).
   - `SUPERTONIC_ENDPOINT`: `http://supertonic:7788/v1`
   - `J2V_ALIGN_MODE`: `auto`
   - `J2V_ALIGN_ENDPOINT`: `http://aligner:7799/align`
4. **Domain**: In **General**, enter your public domain (e.g. `https://video.yourdomain.com`).
5. **Deploy**: Click **Deploy**. Coolify provisions SSL certificates and starts all three containers.

---

## 2. Quickstart: Dokploy Deployment

1. **Create Application**: In Dokploy, click **Create Application** → **Compose**.
2. **Repository Settings**: Select **Git**, provide `https://github.com/hardik-choudhary/j2v-rust`, set compose path to `docker-compose.yml`.
3. **Environment**: Paste environment settings from `.env.example`.
4. **Domains**: In the **Domains** tab, map `video.yourdomain.com` to service `j2v-server` on port `8080` with Let's Encrypt enabled.
5. **Deploy**: Click **Deploy**.

---

## 3. Local / VPS Docker Compose

```bash
# Clone and enter repo
git clone https://github.com/hardik-choudhary/j2v-rust.git
cd j2v-rust

# Copy environment template
cp .env.example .env

# Start all three services
docker compose up -d

# Check health and status
docker compose ps
curl http://localhost:8080/health
```

---

## 4. Key Environment Variables

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `J2V_CONCURRENCY` | `2` | Number of simultaneous rendering workers. |
| `J2V_API_KEY` | *(empty)* | Break-glass shared secret (`x-api-key` header or `Bearer`). See `configure-oidc-pocket-id.md`. |
| `J2V_AUTH_MODE` | `auto` | `auto` \| `none` \| `api_key` \| `oidc` \| `hybrid`. |
| `J2V_BASE_URL` | *(empty)* | **Required in oidc/hybrid mode.** Canonical public URL for metadata, login redirects, cookies. |
| `J2V_OIDC_ISSUER` | *(empty)* | OIDC issuer URL (e.g. `https://id.example.com`). |
| `J2V_OIDC_AUDIENCE` | `{base}/mcp` | MCP resource URL required in token `aud` (strict RFC 8707). |
| `J2V_OIDC_DASHBOARD_CLIENT_ID` | *(empty)* | OIDC client ID for dashboard browser login. |
| `J2V_OIDC_DASHBOARD_CLIENT_SECRET` | *(empty)* | OIDC client secret for dashboard login. |
| `J2V_DASHBOARD_ALLOWED_GROUPS` | *(empty)* | IdP groups allowed to view the dashboard. |
| `J2V_DASHBOARD_ADMIN_GROUPS` | *(empty)* | IdP groups allowed to render/cancel/delete/upload. |
| `J2V_SESSION_SECRET` | *(ephemeral)* | HMAC secret for dashboard sessions (min 32 chars, stable in prod). |
| `J2V_ALLOWED_HOSTS` | *(base host)* | Extra allowed Host values for the MCP transport. |
| `J2V_ALLOWED_ORIGINS` | *(empty)* | Allowed browser Origin values (CORS). |
| `J2V_TTL_HOURS` | `24` | Auto-purging retention window for temporary artifacts. |
| `SUPERTONIC_ENDPOINT` | `http://supertonic:7788/v1` | Supertonic TTS daemon base URL (OpenAI-compatible; J2V posts to `/audio/speech`). |
| `J2V_ALIGN_MODE` | `auto` | Forced alignment mode (`auto`, `off`, `estimate`, `required`). |
| `J2V_ALIGN_ENDPOINT` | `http://aligner:7799/align` | MMS aligner endpoint URL. |
| `SARVAM_API_KEY` | *(empty)* | Optional API key for Sarvam AI Indic voices. |
| `HF_TOKEN` | *(empty)* | Optional Hugging Face token for higher rate limits. |

---

## 5. Persistent Storage & Backups

The stack declares two named volumes:
- `j2v-data`: Preserves rendered MP4/WebM videos (`/app/data/artifacts`) and uploaded images/audio (`/app/data/assets`).
- `j2v-hf-cache`: Preserves downloaded Hugging Face model weights (`/root/.cache/huggingface`) across container rebuilds.

To back up project data:
```bash
docker run --rm -v j2v-data:/data -v $(pwd):/backup alpine tar czf /backup/j2v-data-backup.tar.gz /data
```

---

## 6. Verification & Troubleshooting

- **Check Health**: `curl http://localhost:8080/health`
- **Dashboard UI**: Open `http://localhost:8080/ui` (OIDC session login when auth is enabled).
- **MCP SSE Stream**: Connect AI agents to `http://localhost:8080/mcp`.
- **View Logs**:
  ```bash
  docker compose logs -f j2v-server
  docker compose logs -f supertonic
  docker compose logs -f aligner
  ```
