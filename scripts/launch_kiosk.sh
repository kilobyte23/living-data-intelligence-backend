#!/bin/bash

# Configuration
BACKEND_PORT=8001
FRONTEND_PORT=5173
FRONTEND_URL="http://localhost:$FRONTEND_PORT"
PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Chrome Path on macOS
CHROME_PATH="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"

# Function to kill processes on exit
cleanup() {
    echo "Stopping Living Data Intelligence Platform..."
    
    if [ ! -z "$BACKEND_PID" ]; then
        echo "Killing Backend (PID: $BACKEND_PID)..."
        kill "$BACKEND_PID" 2>/dev/null
    fi
    
    if [ ! -z "$FRONTEND_PID" ]; then
        echo "Killing Frontend (PID: $FRONTEND_PID)..."
        kill "$FRONTEND_PID" 2>/dev/null
    fi
    
    # Also try to clean up any orphaned python/node processes on these ports just in case
    echo "Cleaning up ports..."
    lsof -ti :$BACKEND_PORT | xargs kill -9 2>/dev/null
    lsof -ti :$FRONTEND_PORT | xargs kill -9 2>/dev/null
    
    echo "Shutdown complete."
}

# Trap exit signals
trap cleanup EXIT INT TERM

echo "=== Living Data Intelligence Kiosk Launcher ==="
echo "Project Root: $PROJECT_ROOT"

# 1. Start Backend
echo "Starting Backend..."
source "$PROJECT_ROOT/backend/venv/bin/activate"
export PROTOCOL_BUFFERS_PYTHON_IMPLEMENTATION=python
python "$PROJECT_ROOT/backend/main.py" > "$PROJECT_ROOT/backend.log" 2>&1 &
BACKEND_PID=$!
echo "Backend started (PID: $BACKEND_PID)"

# 2. Start Frontend
echo "Starting Frontend..."
cd "$PROJECT_ROOT/frontend"
npm run dev > "$PROJECT_ROOT/frontend.log" 2>&1 &
FRONTEND_PID=$!
echo "Frontend started (PID: $FRONTEND_PID)"

# 3. Wait for services to be ready
echo "Waiting for services to start..."

# Wait for Backend
RETRIES=30
while ! nc -z localhost $BACKEND_PORT; do
  RETRIES=$((RETRIES-1))
  if [ $RETRIES -le 0 ]; then
    echo "Backend failed to start."
    exit 1
  fi
  sleep 1
done
echo "Backend is ready."

# Wait for Frontend
RETRIES=30
while ! nc -z localhost $FRONTEND_PORT; do
  RETRIES=$((RETRIES-1))
  if [ $RETRIES -le 0 ]; then
    echo "Frontend failed to start."
    exit 1
  fi
  sleep 1
done
echo "Frontend is ready."

# 4. Launch Kiosk Mode
if [ -f "$CHROME_PATH" ]; then
    echo "Launching Chrome in Kiosk Mode..."
    echo "Press Cmd+Q to exit Kiosk Mode and shutdown the application."
    
    # Note: --kiosk forces full screen mode. --app creates a window without address bar.
    # We use 'wait' to block the script until Chrome exits.
    "$CHROME_PATH" --kiosk --app="$FRONTEND_URL" --new-window --no-first-run --no-default-browser-check --user-data-dir="$PROJECT_ROOT/.kiosk_profile"
    
    echo "Chrome exited."
else
    echo "Error: Google Chrome not found at $CHROME_PATH"
    echo "Please install Google Chrome or update the script path."
    exit 1
fi
