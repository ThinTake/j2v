# Use an official lightweight Python image
FROM python:3.11-slim

# Set the working directory inside the container
WORKDIR /app

# Install curl for container healthchecks
RUN apt-get update && apt-get install -y --no-install-recommends \
    curl \
 && rm -rf /var/lib/apt/lists/*

# Upgrade pip and install supertonic with the [serve] extras
# which includes fastapi and uvicorn
RUN pip install --no-cache-dir --upgrade pip && \
    pip install --no-cache-dir 'supertonic[serve]'

# Pre-bake Supertonic 3 model weights directly into container image to eliminate runtime downloads
ENV SUPERTONIC_CACHE_DIR=/root/.cache/supertonic3
RUN python -c "from supertonic.pipeline import TTS; TTS(model='supertonic-3')"

# Expose the default port (7788)
EXPOSE 7788

# Command to run the server
# We must bind to 0.0.0.0 so it can be accessed from outside the container
ENTRYPOINT ["supertonic", "serve", "--host", "0.0.0.0", "--port", "7788"]