#!/usr/bin/env python3
"""Signs the screen's Spotify page in to your account, once.

1. At https://developer.spotify.com/dashboard create an app with the redirect URI
   http://127.0.0.1:8888/callback and the Web API.
2. Run this with the app's client ID; it asks for the client secret without echoing it, opens the
   sign-in page and catches Spotify's answer on 127.0.0.1:8888.
3. It writes spotify.json (client ID, secret and the refresh token the page renews its access
   with) and, with --push, puts it on the device over adb as /userdata/open-cgs2/spotify.json,
   readable by root only.

With --from-device it signs in again with the app already on the device (a new sign-in for new
permissions), taking its client ID and secret from there without showing them.

Usage: scripts/spotify-auth.py CLIENT_ID [--push] [--out spotify.json]
       scripts/spotify-auth.py --from-device [--out spotify.json]
"""

import argparse
import base64
import getpass
import http.server
import json
import os
import secrets
import subprocess
import sys
import urllib.parse
import urllib.request
import webbrowser

REDIRECT = "http://127.0.0.1:8888/callback"
SCOPES = "user-read-currently-playing user-read-playback-state user-modify-playback-state"
DEVICE_PATH = "/userdata/open-cgs2/spotify.json"


def wait_for_code(state):
    got = {}

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            query = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
            if query.get("state", [""])[0] != state:
                self.send_response(400)
                self.end_headers()
                return
            got["code"] = query.get("code", [""])[0]
            got["error"] = query.get("error", [""])[0]
            self.send_response(200)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.end_headers()
            self.wfile.write(b"Done, you can close this tab.")

        def log_message(self, *args):
            pass

    server = http.server.HTTPServer(("127.0.0.1", 8888), Handler)
    while "code" not in got:
        server.handle_request()
    server.server_close()
    if got["error"] or not got["code"]:
        sys.exit(f"Spotify refused: {got['error'] or 'no code'}")
    return got["code"]


def main():
    parser = argparse.ArgumentParser(description="Signs the screen's Spotify page in.")
    parser.add_argument("client_id", nargs="?")
    parser.add_argument("--from-device", action="store_true", help="reuse the app on the device and put the new sign-in back")
    parser.add_argument("--push", action="store_true", help=f"put it on the device as {DEVICE_PATH}")
    parser.add_argument("--out", default="spotify.json")
    args = parser.parse_args()
    if args.from_device:
        old = json.loads(subprocess.run(["adb", "shell", f"cat {DEVICE_PATH}"], check=True, capture_output=True).stdout)
        args.client_id, secret, args.push = old["client_id"], old["client_secret"], True
    elif args.client_id:
        secret = getpass.getpass("Client secret: ").strip()
    else:
        parser.error("give CLIENT_ID or --from-device")
    state = secrets.token_urlsafe(16)
    url = "https://accounts.spotify.com/authorize?" + urllib.parse.urlencode({
        "client_id": args.client_id, "response_type": "code", "redirect_uri": REDIRECT,
        "scope": SCOPES, "state": state,
    })
    print(f"Sign in at:\n  {url}")
    webbrowser.open(url)
    code = wait_for_code(state)

    basic = base64.b64encode(f"{args.client_id}:{secret}".encode()).decode()
    request = urllib.request.Request(
        "https://accounts.spotify.com/api/token",
        data=urllib.parse.urlencode({"grant_type": "authorization_code", "code": code, "redirect_uri": REDIRECT}).encode(),
        headers={"Authorization": f"Basic {basic}", "Content-Type": "application/x-www-form-urlencoded"},
    )
    with urllib.request.urlopen(request) as response:
        token = json.load(response)
    saved = {"client_id": args.client_id, "client_secret": secret, "refresh_token": token["refresh_token"]}

    fd = os.open(args.out, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        json.dump(saved, f)
    print(f"Saved {args.out}")
    if args.push:
        subprocess.run(["adb", "push", args.out, DEVICE_PATH], check=True, stdout=subprocess.DEVNULL)
        subprocess.run(["adb", "shell", f"chmod 600 {DEVICE_PATH}; killall qmlscene"], check=True)
        print(f"On the device as {DEVICE_PATH}; the screen restarts with it")


if __name__ == "__main__":
    main()
