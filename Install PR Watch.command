#!/bin/bash
# Double-click to set up PR watch: opens the setup wizard in your browser.
# (In a terminal, ./install.sh does the same without the browser.)
cd "$(dirname "$0")" || exit 1
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
if [ ! -x /usr/bin/python3 ]; then
  echo "Python 3 is missing. Install the Xcode command line tools first:"
  echo "    xcode-select --install"
  xcode-select --install 2>/dev/null
  exit 1
fi
STATE=$(/usr/bin/python3 -c 'import sys; sys.path.insert(0, "bin"); import prwatch; print(prwatch.load(allow_missing=True)["state_dir"])')
mkdir -p "$STATE"
nohup /usr/bin/python3 dashboard/server.py --setup --open >> "$STATE/dashboard.out" 2>&1 &
echo "The setup is opening in your browser. You can close this window."
