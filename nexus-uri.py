#!/usr/bin/env python3
"""nexus-uri.py — print the first download URI from a Nexus download_link.json, URL-encoded.

The API returns paths with literal spaces ("NMCs Textures NV MEDIUM Pack..."), which curl
rejects (http=000). Quoting the path fixes it; the query string must keep its '&' and '='.
"""
import json
import sys
import urllib.parse

try:
    links = json.load(sys.stdin)
except Exception:
    sys.exit(1)
if not isinstance(links, list) or not links:
    sys.exit(1)
uri = links[0].get("URI", "")
if not uri:
    sys.exit(1)
# Keep the scheme/host/query delimiters; quote everything else (spaces, parentheses, apostrophes).
print(urllib.parse.quote(uri, safe=":/?&=%#~+"))
