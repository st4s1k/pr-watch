-- Starts the local PR watch dashboard, or reopens the one already running, in the browser.
-- install.sh compiles this into ~/Desktop/<title>.app after replacing the two placeholders below.
on run
	do shell script "export PR_WATCH_CONFIG=\"__CONFIG__\"; mkdir -p \"__STATE_DIR__\" && nohup /usr/bin/python3 \"__REPO_DIR__/dashboard/server.py\" --open >> \"__STATE_DIR__/dashboard.out\" 2>&1 &"
end run
