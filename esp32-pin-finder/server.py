#!/usr/bin/env python3
"""
ESP32 Pin Finder — Local HTTP & USB Serial Bridge Server.

- Menggunakan 100% Python Standard Library untuk melayani antarmuka web interaktif.
- Jika `pyserial` terpasang, otomatis membuka jembatan USB Serial (COM port)
  sehingga bekerja di SEMUA browser (Chrome, Edge, Firefox, Brave).
- Jika `pyserial` belum terpasang, antarmuka tetap berjalan di http://127.0.0.1:<port>
  dan langsung mendukung Web Serial API bawaan Chrome / Edge.
"""

from __future__ import annotations

import argparse
import json
import mimetypes
import os
import queue
import socket
import sys
import threading
import time
import webbrowser
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

try:
    import serial  # type: ignore
    import serial.tools.list_ports  # type: ignore

    HAS_PYSERIAL = True
except ImportError:
    serial = None  # type: ignore
    HAS_PYSERIAL = False


WEB_DIR = Path(__file__).resolve().parent / "web"
ESP_PORT_HINTS = (
    "cp210",
    "silicon labs",
    "ch340",
    "ch341",
    "ch9102",
    "ftdi",
    "usb serial",
    "usb-serial",
    "esp32",
    "jtag",
    "uart",
)


class SerialBridge:
    """Thread-safe USB Serial manager with Server-Sent Events (SSE) broadcast."""

    def __init__(self) -> None:
        self._lock = threading.RLock()
        self._ser: Any = None
        self._port: str | None = None
        self._baud: int = 115200
        self._stop_event = threading.Event()
        self._reader_thread: threading.Thread | None = None
        self._subscribers: list[queue.Queue[str]] = []
        self._sub_lock = threading.Lock()
        self._last_info: dict[str, Any] | None = None

    def list_ports(self) -> list[dict[str, Any]]:
        if not HAS_PYSERIAL:
            return []
        ports: list[dict[str, Any]] = []
        for p in serial.tools.list_ports.comports():
            desc = p.description or ""
            hwid = p.hwid or ""
            combined = f"{desc} {hwid} {p.manufacturer or ''}".lower()
            likely = any(h in combined for h in ESP_PORT_HINTS)
            ports.append(
                {
                    "device": p.device,
                    "description": desc,
                    "manufacturer": p.manufacturer or "",
                    "hwid": hwid,
                    "likely_esp32": likely,
                }
            )
        ports.sort(key=lambda item: (not item["likely_esp32"], item["device"]))
        return ports

    def status(self) -> dict[str, Any]:
        with self._lock:
            connected = bool(self._ser is not None and self._ser.is_open)
            return {
                "ok": True,
                "pyserial": HAS_PYSERIAL,
                "connected": connected,
                "port": self._port if connected else None,
                "baud": self._baud,
                "device_info": self._last_info if connected else None,
            }

    def subscribe(self) -> queue.Queue[str]:
        q: queue.Queue[str] = queue.Queue(maxsize=256)
        with self._sub_lock:
            self._subscribers.append(q)
        return q

    def unsubscribe(self, q: queue.Queue[str]) -> None:
        with self._sub_lock:
            if q in self._subscribers:
                self._subscribers.remove(q)

    def _broadcast(self, payload: dict[str, Any]) -> None:
        encoded = json.dumps(payload, ensure_ascii=False)
        with self._sub_lock:
            dead: list[queue.Queue[str]] = []
            for q in self._subscribers:
                try:
                    q.put_nowait(encoded)
                except queue.Full:
                    dead.append(q)
            for q in dead:
                if q in self._subscribers:
                    self._subscribers.remove(q)

    def connect(self, port: str, baud: int = 115200) -> dict[str, Any]:
        if not HAS_PYSERIAL:
            raise RuntimeError(
                "Modul pyserial tidak terpasang. Jalankan 'pip install pyserial' atau gunakan mode Web Serial."
            )
        port = port.strip()
        if not port:
            raise ValueError("Nama port COM wajib dipilih.")

        with self._lock:
            self._disconnect_locked(send_all_off=False)

            ser = serial.Serial()
            ser.port = port
            ser.baudrate = int(baud)
            ser.timeout = 0.15
            ser.write_timeout = 1.0
            # Jaga DTR/RTS LOW agar board ESP32 tidak masuk mode bootloader saat port dibuka
            ser.dtr = False
            ser.rts = False
            ser.open()

            self._ser = ser
            self._port = port
            self._baud = int(baud)
            self._last_info = None
            self._stop_event.clear()

            self._reader_thread = threading.Thread(
                target=self._reader_loop,
                name="esp32-serial-reader",
                daemon=True,
            )
            self._reader_thread.start()

        self._broadcast(
            {
                "type": "connection",
                "connected": True,
                "port": port,
                "baud": int(baud),
            }
        )

        # Beri jeda singkat jika board baru reset lalu minta INFO
        time.sleep(0.25)
        try:
            self.send_command("INFO")
        except Exception:
            pass

        return self.status()

    def disconnect(self) -> dict[str, Any]:
        with self._lock:
            self._disconnect_locked(send_all_off=True)
        self._broadcast({"type": "connection", "connected": False, "port": None})
        return self.status()

    def _disconnect_locked(self, send_all_off: bool) -> None:
        if self._ser is not None:
            if send_all_off and self._ser.is_open:
                try:
                    self._ser.write(b"ALL_OFF\n")
                    self._ser.flush()
                    time.sleep(0.06)
                except Exception:
                    pass
            self._stop_event.set()
            try:
                self._ser.close()
            except Exception:
                pass
            self._ser = None
        self._port = None
        self._last_info = None

    def send_command(self, command: str) -> None:
        clean = command.strip().replace("\r", "").replace("\n", "")
        if not clean:
            raise ValueError("Perintah kosong.")
        with self._lock:
            if self._ser is None or not self._ser.is_open:
                raise RuntimeError("ESP32 belum terhubung.")
            self._ser.write((clean + "\n").encode("utf-8"))
            self._ser.flush()
        self._broadcast({"type": "tx", "line": clean})

    def _reader_loop(self) -> None:
        buf = bytearray()
        while not self._stop_event.is_set():
            with self._lock:
                ser = self._ser
            if ser is None or not ser.is_open:
                break
            try:
                chunk = ser.read(256)
                if not chunk:
                    continue
                buf.extend(chunk)
                while b"\n" in buf:
                    raw_line, _, rest = buf.partition(b"\n")
                    buf = bytearray(rest)
                    text = raw_line.decode("utf-8", errors="replace").strip()
                    if not text:
                        continue
                    parsed: Any = None
                    if text.startswith("{") and text.endswith("}"):
                        try:
                            parsed = json.loads(text)
                            if isinstance(parsed, dict) and parsed.get("event") == "info":
                                with self._lock:
                                    self._last_info = parsed
                        except json.JSONDecodeError:
                            parsed = None
                    self._broadcast({"type": "rx", "line": text, "json": parsed})
            except Exception as exc:
                if not self._stop_event.is_set():
                    self._broadcast(
                        {
                            "type": "error",
                            "message": f"Koneksi serial terputus: {exc}",
                        }
                    )
                    with self._lock:
                        self._disconnect_locked(send_all_off=False)
                    self._broadcast({"type": "connection", "connected": False, "port": None})
                break


BRIDGE = SerialBridge()


class PinFinderHandler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, format: str, *args: Any) -> None:
        # Log ringkas hanya untuk error atau koneksi penting
        return

    def _send_json(self, status: int, data: dict[str, Any]) -> None:
        body = json.dumps(data, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def _read_json_body(self) -> dict[str, Any]:
        length = int(self.headers.get("Content-Length", "0") or "0")
        if length <= 0:
            return {}
        if length > 65536:
            raise ValueError("Payload terlalu besar.")
        raw = self.rfile.read(length)
        data = json.loads(raw.decode("utf-8"))
        if not isinstance(data, dict):
            raise ValueError("Payload JSON harus berupa objek.")
        return data

    def do_GET(self) -> None:
        parsed = urlparse(self.path)
        path = parsed.path

        if path == "/api/health" or path == "/api/status":
            self._send_json(HTTPStatus.OK, BRIDGE.status())
            return

        if path == "/api/ports":
            self._send_json(
                HTTPStatus.OK,
                {
                    "ok": True,
                    "pyserial": HAS_PYSERIAL,
                    "ports": BRIDGE.list_ports(),
                },
            )
            return

        if path == "/api/events":
            self._handle_sse()
            return

        self._serve_static(path)

    def do_POST(self) -> None:
        parsed = urlparse(self.path)
        path = parsed.path

        try:
            if path == "/api/connect":
                body = self._read_json_body()
                port = str(body.get("port", ""))
                baud = int(body.get("baud", 115200))
                st = BRIDGE.connect(port=port, baud=baud)
                self._send_json(HTTPStatus.OK, st)
                return

            if path == "/api/disconnect":
                st = BRIDGE.disconnect()
                self._send_json(HTTPStatus.OK, st)
                return

            if path == "/api/send":
                body = self._read_json_body()
                cmd = str(body.get("command", ""))
                BRIDGE.send_command(cmd)
                self._send_json(HTTPStatus.OK, {"ok": True, "command": cmd})
                return

            self._send_json(HTTPStatus.NOT_FOUND, {"ok": False, "error": "Endpoint tidak ditemukan."})
        except Exception as exc:
            self._send_json(HTTPStatus.BAD_REQUEST, {"ok": False, "error": str(exc)})

    def _handle_sse(self) -> None:
        self.send_response(HTTPStatus.OK)
        self.send_header("Content-Type", "text/event-stream; charset=utf-8")
        self.send_header("Cache-Control", "no-cache")
        self.send_header("Connection", "keep-alive")
        self.end_headers()

        sub = BRIDGE.subscribe()
        try:
            hello = json.dumps({"type": "hello", "status": BRIDGE.status()}, ensure_ascii=False)
            self.wfile.write(f"data: {hello}\n\n".encode("utf-8"))
            self.wfile.flush()

            while True:
                try:
                    msg = sub.get(timeout=15.0)
                    self.wfile.write(f"data: {msg}\n\n".encode("utf-8"))
                    self.wfile.flush()
                except queue.Empty:
                    self.wfile.write(b": keepalive\n\n")
                    self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError, OSError):
            pass
        finally:
            BRIDGE.unsubscribe(sub)

    def _serve_static(self, req_path: str) -> None:
        rel = "index.html" if req_path in ("", "/") else req_path.lstrip("/")
        target = (WEB_DIR / rel).resolve()
        if not str(target).startswith(str(WEB_DIR.resolve())) or not target.is_file():
            self.send_error(HTTPStatus.NOT_FOUND, "File tidak ditemukan")
            return

        ctype, _ = mimetypes.guess_type(str(target))
        if not ctype:
            ctype = "application/octet-stream"
        if ctype.startswith("text/") or ctype in ("application/javascript", "image/svg+xml"):
            ctype = f"{ctype}; charset=utf-8"

        data = target.read_bytes()
        self.send_response(HTTPStatus.OK)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)


def find_available_port(host: str, preferred_port: int) -> int:
    for offset in range(20):
        candidate = preferred_port + offset
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            try:
                s.bind((host, candidate))
                return candidate
            except OSError:
                continue
    return preferred_port


def main() -> int:
    parser = argparse.ArgumentParser(description="ESP32 Pin Finder Local Server")
    parser.add_argument("--host", default="127.0.0.1", help="Bind address (default: 127.0.0.1)")
    parser.add_argument("--port", type=int, default=8765, help="Port HTTP lokal (default: 8765)")
    parser.add_argument("--no-browser", action="store_true", help="Jangan buka browser otomatis")
    args = parser.parse_args()

    if not WEB_DIR.is_dir():
        print(f"[ERROR] Folder web tidak ditemukan: {WEB_DIR}", file=sys.stderr)
        return 1

    port = find_available_port(args.host, args.port)
    url = f"http://{args.host}:{port}"

    server = ThreadingHTTPServer((args.host, port), PinFinderHandler)
    server.daemon_threads = True

    mode_str = "USB Bridge (pyserial aktif) + Web Serial API" if HAS_PYSERIAL else "Web Serial API (Chrome/Edge)"
    print("========================================================")
    print("  ESP32 Pin Finder — Interactive Relay Discovery Studio")
    print("========================================================")
    print(f"  URL       : {url}")
    print(f"  Transport : {mode_str}")
    print("  Tekan Ctrl+C untuk menutup server.")
    print("========================================================")

    if not args.no_browser:
        threading.Timer(0.6, lambda: webbrowser.open(url)).start()

    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\n[INFO] Mematikan semua pin aktif & menutup server...")
    finally:
        try:
            BRIDGE.disconnect()
        except Exception:
            pass
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
