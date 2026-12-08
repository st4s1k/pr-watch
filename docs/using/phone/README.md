# On your phone

See your PRs and press their buttons from your phone, on the same Wi-Fi as the Mac. Nothing is opened to the
internet. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

> The phone's page is set aside for now (DECISIONS "The page moves to htmx", its Then of 2026-11-20): it went with the web
> page when the window took over (part 36 of the egui window). The switch below still listens on the Wi-Fi address, but
> nothing opens there until the phone gets a page of its own.

Turn it on in ⚙ Settings → [Phone](../../configuration/phone/README.md), **Open on your phone**.

- On, the dashboard also listens on the Mac's Wi-Fi address and shows it (`http://192.168.1.20:<port>/?t=…`) with
  **Copy** and a QR code to scan. Off stops it.
- Plain http on your Wi-Fi: fine at home, not on public Wi-Fi.
- It remembers the network it was turned on in. On another network it stops by itself; back home it starts again.
  With no network, or the port used by another app, Settings says so in one line.
- Only devices of that network get in, and the token is still needed.
- If macOS asks whether `prw` may accept incoming connections, choose Allow.
- The setup, updates, Undo last save, a review's terminal, Delete branch and Delete merged branches… (merged PRs) open
  only on the Mac. A Settings save from the phone cannot change your login, GitHub host, folders, reference repos, Jira site, update branch, auto-update or the session
  list.
- Uninstall switches it off.
