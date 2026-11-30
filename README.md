# Custom Capes

A client-side Starling native mod that draws capes from a public GitHub registry.
The cape owner and observers must run the mod; without it an observer sees the
vanilla cape or elytra. Servers need nothing.

The package pins Sunrise `26.3` build
`3afc2a437476442cc95d62ff17c5edeef642c220` and Mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`. It uses one
`[[native.mixin]]` HEAD on `native_client_tick_pre` to apply cached registry
capes to other player entities through the game's own cape layer. The local
player's cape is written into the game's wardrobe, so the native cape path draws
it, including over an elytra.

## Install

1. Copy `custom_capes.smod` into the instance's `sunrise-mods/` folder beside
   `options.txt`, then Compile. The launcher builds the source against the
   pinned game build.
2. Enable native code and turn the mod on. The usual line beside `options.txt`
   in `sunrise-mods.txt` is:

   ```text
   mod.custom_capes:true
   ```

3. Restart the game. At client setup the mod starts the index fetch. Every
   world join, dimension change, and profile switch refreshes it and downloads
   the active cape. The first run creates the config at
   `config/custom_capes/config.json`.

The registry defaults point at the intended Pages/jsDelivr deployment. If the
repository owner or name is different, edit `baseUrl` and `mirrorUrl` in the
config; no rebuild is needed.

## Config

```json
{
  "enabled": true,
  "showOwnCape": true,
  "showOthersCapes": true,
  "preferOfficialCape": false,
  "nameFallback": "always",
  "baseUrl": "https://moarthy2.github.io/moarthy2/",
  "mirrorUrl": "https://cdn.jsdelivr.net/gh/moarthy2/moarthy2@main/"
}
```

- `enabled` turns custom cape rendering, index fetches, and new cape downloads
  off. A disabled mod leaves the game's existing choice alone.
- `showOwnCape` controls the local player's third-person model.
- `showOthersCapes` controls registry capes on other players' models. Turning it
  off restores the server's cape or elytra for them.
- `preferOfficialCape` is false by default. When true, the mod leaves the
  server's cape or elytra in place for every player instead of applying a
  registry cape.
- `nameFallback` is `always` (match the selected profile name) or `offline-only`
  (match a name only when the profile UUID is the offline UUID of that name).
- `baseUrl` is fetched first; `mirrorUrl` is the fallback. Both must be HTTPS and
  end in `/`. They are the only hosts the mod contacts, with redirects refused.
  jsDelivr branch caches can lag behind Pages for up to its edge TTL; Pages is
  authoritative.

The config is re-read before each index refresh. A malformed config is logged
and the defaults are used for that refresh.

## Behaviour

- **Premium UUID**: an entry under `uuids` with the player's 32-hex UUID wins.
- **Name**: a case-insensitive `names` entry applies to the playing profile,
  subject to `nameFallback`. One `name-` registry upload covers a premium and a
  cracked account with the same name. A UUID entry always wins over a name
  entry.
- **Offline/cracked**: the client derives the same offline UUID as the server
  (MD5 of `OfflinePlayer:<name>`, UUID v3). No session, Mojang API, or skin
  request is made.
- **Capes**: the PNG is validated as 64x32 or 128x64, at most 64 KB, and its
  first-16-hex SHA-256 must equal the index path. 128x64 images are sampled down
  to the 64x32 cape area. The decoded 64x64 buffer keeps the cape region in the
  top half and leaves the lower half transparent.
- **Cache**: `<instance>/custom_capes/cache/index.json` and
  `capes/<hash16>.png`. One worker thread handles network and caching; cape
  files untouched for 30 days are removed at startup.
- **Native choice**: the resolved PNG is written to
  `game-wardrobe/images/<sha256>.png` and only the playing profile in
  `sunrise-skins.json` gets `{"local":"<sha256>"}`. Other profiles keep their
  own choices. Hidden choices are left alone.
- **Other players**: a player entity's UUID and profile name are resolved
  through the same index. A missing cape is queued for download; once cached and
  decoded, the client uploads it to a cape slot and sets the entity's `cape`.
  The check runs every client tick, so a cape fetched after a player appears is
  drawn without rejoining.
- **Data**: all state is under `starling/`: `custom_capes/cache/`,
  `config/custom_capes/config.json`, `game-wardrobe/images/`, and the game's
  `sunrise-skins.json`. The selected account name, UUID, and provider are read
  from the game's private `accounts.json`; tokens are never read.
- **Network**: only `index.json` and `capes/<hash16>.png` are requested.
  Redirects, non-HTTPS URLs, oversized responses, wrong dimensions, and hash
  mismatches are rejected. Failures are logged once per attempt and never crash
  the game.

## Build

The pinned build has no published SDK. Build a local SDK from the Starling
checkout at the pinned commit, then use a debug `cargo-sunrise-mod` that trusts
the SDK's throwaway key:

```sh
git clone https://github.com/starling-client/starling
cd starling
git checkout 3afc2a437476442cc95d62ff17c5edeef642c220
tools/developer_sdk.sh "$PWD/target/developer-sdk-3afc"
cargo build --locked -p cargo-sunrise-mod

export SUNRISE_SDK_BASE="$PWD/target/developer-sdk-3afc"
SUNRISE_SDK_TRUSTED_KEY=$(cat "$SUNRISE_SDK_BASE/developer-key.pub")
export SUNRISE_SDK_TRUSTED_KEY
export PATH="$PWD/target/debug:$PATH"

cd /path/to/custom-capes-v2
cargo sunrise-mod check
cargo sunrise-mod build
```

The package is written to `target/sunrise-mod/custom_capes.smod`. GitHub
Actions runs the same steps in `.github/workflows/build.yml`; download the
`custom_capes-smod` artifact from a run and copy it to the instance's
`sunrise-mods/` folder.

## Limitations

- **Modded observers only.** Other players see a registry cape only when their
  client runs this mod.
- **One native choice per account.** Only the playing profile receives the
  registry cape locally.
- **Exact build only.** The native mixin ties the package to the pinned build.
- **No in-game visual test was possible here.** The package builds and passes
  the static checks; visual behaviour on the exact game build needs a manual
  test.
- The mod is native and unsandboxed; use the same trust rules as any native mod.
- No settings UI is provided; edit the JSON config.
- The mod is client-only and does not change server data or other players'
  clients.
