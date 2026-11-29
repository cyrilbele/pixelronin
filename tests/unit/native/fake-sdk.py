#!/usr/bin/env python3
"""One private test process implementing the line-framed SDK protocol."""

import json
import os
import sys

project = None
for line in sys.stdin:
    request = json.loads(line)
    method = request["method"]
    if method == "end":
        sys.exit(0)
    if method in ("open", "create", "copy"):
        project = request["path"]
        result = request.copy()
    elif method in ("read", "spriteOp"):
        if project is None:
            print('{"ok":false,"error":"missing project"}', flush=True)
            continue
        result = {"path": project, "method": method}
    elif method == "malformed":
        print("[]", flush=True)
        continue
    elif method == "missing":
        print('{"ok":true}', flush=True)
        continue
    elif method == "error":
        print('{"ok":false,"error":"invalid request"}', flush=True)
        continue
    else:
        result = {"cache": sys.argv[3], "tools": os.environ.get("PIXELRONIN_TOOLCHAIN")}
    print(json.dumps({"ok": True, "data": result}), flush=True)
