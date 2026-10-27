# Use an official lightweight Python image
FROM python:3.11-slim

# Set the working directory inside the container
WORKDIR /app

# Upgrade pip and install supertonic with the [serve] extras
# which includes fastapi and uvicorn
RUN pip install --no-cache-dir --upgrade pip && \
    pip install --no-cache-dir 'supertonic[serve]'

# Expose the default port (7788)
EXPOSE 7788

# Command to run the server
# We must bind to 0.0.0.0 so it can be accessed from outside the container
ENTRYPOINT ["supertonic", "serve", "--host", "0.0.0.0", "--port", "7788"]