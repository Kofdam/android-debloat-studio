#!/usr/bin/env bash
# Запуск локальной веб-панели Android Debloat Studio
cd "$(dirname "$0")"
echo "Запуск веб-сервера Android Debloat Studio..."
python3 server.py &
SERVER_PID=$!
sleep 1
if command -v open >/dev/null 2>&1; then
  open "http://127.0.0.1:8765"
elif command -v xdg-open >/dev/null 2>&1; then
  xdg-open "http://127.0.0.1:8765" >/dev/null 2>&1 || true
fi
echo "Панель открыта в браузере: http://127.0.0.1:8765"
echo "Для остановки нажмите Ctrl+C"
wait $SERVER_PID
