# Settings → Phone

Your PRs and their buttons on your phone. Back to [Configuration](../README.md) or the [README](../../../README.md).
Using it: [Using → On your phone](../../using/phone/README.md).

> The phone's page is set aside for now (DECISIONS "The page moves to htmx", its Then of 2026-11-20): it went with the web
> page when the window took over (part 36 of the egui window). The switch below still listens on the Wi-Fi address, but
> nothing opens there until the phone gets a page of its own. The pictures and lines under it describe the page that went.

Open it with ⚙, or the link `#settings/phone`.

![Settings, Phone](settings-phone.png)

### Open on your phone

See your PRs and press their buttons from your phone, on the same Wi-Fi as this Mac. It turns on and off at once,
with no Save. Nothing is opened to the internet. It is plain http, so use it at home, not on public Wi-Fi.

Once on, it shows the address with **Copy** and a QR code to scan. Only devices on that network get in, and the
address's token is still needed.

One line says where it stands:

- "Listening on" names the network your phone must be on.
- "Paused" means this Mac is on another network. It listens again on the network where you turned it on. To use the
  new network, switch it off and on.
- With no network, or with the port used by another app, the line says so. PR Watch tries again by itself.

A press that does not switch says why in red, and the reason stays until your next press.

The setup, updates, Undo last save, the review terminal and Delete branch (merged PRs) open only on the Mac. The
dashboard stays up while this is on.

Key `phone_access`, default `false`.
