#!/usr/bin/env bash
# Builds FreeRDP (relocatable, built-in channels) + rusty-mstsc and assembles dist/rusty-mstsc.app
# Needs Homebrew on the BUILD machine only. The finished .app has no external dependencies.
set -euo pipefail
cd "$(dirname "$0")"
ROOT="$PWD"
FREERDP_REF="${FREERDP_REF:-3.16.0}"          # FreeRDP git tag
VENDOR="$ROOT/vendor/freerdp"
SRC="$ROOT/build/freerdp-src"
APP="$ROOT/dist/rusty-mstsc.app"
VER="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"

command -v brew >/dev/null || { echo "Homebrew required on build machine"; exit 1; }
brew install cmake ninja pkg-config git sdl3 sdl3_ttf sdl3_image openssl@3 cjson dylibbundler >/dev/null

# ---- 1. FreeRDP from source: channels compiled in (no dlopen addins), no X11/server/proxy ----
if [ ! -f "$VENDOR/.stamp-nodialog-15" ] || ! ls "$VENDOR"/bin/sdl*freerdp* >/dev/null 2>&1; then
  rm -rf "$SRC"; mkdir -p "$SRC" "$VENDOR"
  git clone --depth 1 --branch "$FREERDP_REF" https://github.com/FreeRDP/FreeRDP.git "$SRC"
  # hide the SDL "Connecting..." popup (big-font window): make its show/raise calls no-ops
  DLG="$SRC/client/SDL/SDL3/dialogs/sdl_connection_dialog.cpp"
  if [ -f "$DLG" ]; then
    perl -0pi -e 's/SDL_ShowWindow\(_window\.get\(\)\)/true/g; s/SDL_RaiseWindow\(_window\.get\(\)\)/true/g' "$DLG"
    echo "--- remaining Show/Raise calls in $DLG (expect none for the dialog window):"
    grep -n "SDL_ShowWindow\|SDL_RaiseWindow" "$DLG" || echo "(none)"
  else
    echo "WARN: $DLG not found, popup NOT hidden. Run: grep -rln ConnectionDialog $SRC/client/SDL"
  fi
  # the popup above is hidden, but after an error FreeRDP still waited 15 s for it before it exited. Do not wait.
  DLGH="$SRC/client/SDL/SDL3/dialogs/sdl_connection_dialog.hpp"
  perl -pi -e 's/timeoutMS = 15000/timeoutMS = 1/' "$DLGH"
  grep -q "timeoutMS = 1)" "$DLGH" || echo "(error-wait patch did not match: check $DLGH)"
  # shrink the popup text: sdl_widget.cpp opens the UI font at 64pt. Tune with POPUP_PT=<pt> ./build-app.sh
  WID="$SRC/client/SDL/SDL3/dialogs/sdl_widget.cpp"
  POPUP_PT="${POPUP_PT:-14}"
  if [ -f "$WID" ]; then
    POPUP_PT="$POPUP_PT" perl -pi -e 's/TTF_OpenFontIO\(ops, true, 64\)/TTF_OpenFontIO(ops, true, $ENV{POPUP_PT})/' "$WID"
    grep -n "TTF_OpenFontIO(ops" "$WID" || echo "(font patch did not match: check $WID)"
  else
    echo "WARN: $WID not found, popup font NOT changed"
  fi
  # create the connection popup hidden: its show/raise calls are no-ops, so SDL's default visible window must not appear
  WL="$SRC/client/SDL/SDL3/dialogs/sdl_widget_list.cpp"
  if [ -f "$WL" ]; then
    perl -pi -e 's/SDL_WINDOW_MOUSE_FOCUS \| SDL_WINDOW_INPUT_FOCUS/SDL_WINDOW_HIDDEN | SDL_WINDOW_MOUSE_FOCUS | SDL_WINDOW_INPUT_FOCUS/' "$WL"
    grep -n "SDL_WINDOW_HIDDEN" "$WL" || echo "(hidden-window patch did not match: check $WL)"
  else
    echo "WARN: $WL not found, popup NOT hidden"
  fi
  SWIN="$SRC/client/SDL/SDL3/sdl_window.cpp"
  # FIX (the real full-screen bug): with /f FreeRDP connects at the point size (1512x982 on Retina) and should then
  # ask the server for the window's pixel size. But the window's size event arrives before the display channel is
  # ready, and in full screen nothing re-sends the request. So send it when the channel becomes ready.
  SDISP="$SRC/client/SDL/SDL3/sdl_disp.cpp"
  perl -0pi -e 's/(\t_activated = true;\n\n\tif \(freerdp_settings_get_bool\(settings, FreeRDP_Fullscreen\)\)\n)\t\treturn CHANNEL_RC_OK;\n/$1\t{\n\t\t(void)sendResize();\n\t\treturn CHANNEL_RC_OK;\n\t}\n/' "$SDISP"
  grep -q "(void)sendResize();" "$SDISP" || echo "(full-screen resize patch did not match: check $SDISP)"
  # FIX: connect at the screen's real pixel size and scale from the start (logon banner included). Upstream tests
  # "content scale > 100", but on macOS SDL3 reports content scale 1.0 and puts the Retina factor in the display
  # mode's pixel_density. So it used the point size (1512x982) and a bogus scale factor.
  SMON="$SRC/client/SDL/SDL3/sdl_monitor.cpp"
  perl -0pi -e 's/\t\tbool highDpi = dpi > 100;\n/\t\tbool highDpi = false;\n\t\tfloat dens = 1.0f;\n\t\tif (auto dm = SDL_GetDesktopDisplayMode(id))\n\t\t\tdens = dm->pixel_density;\n\t\tif ((dens < 1.0f) || (dens > 8.0f))\n\t\t\tdens = 1.0f;\n\t\tif ((dpi < 0.5f) || (dpi > 8.0f))\n\t\t\tdpi = 1.0f;\n\t\trect.w = static_cast<int>(static_cast<float>(rect.w) * dens + 0.5f) & ~1;\n\t\trect.h = static_cast<int>(static_cast<float>(rect.h) * dens + 0.5f);\n/; s/const auto factor = dpi \/ 96\.0f \* 100\.0f;/const auto factor = dpi * dens * 100.0f;/; s/(\t\tmonitors\.emplace_back\(monitor\);\n\t\}\n\treturn freerdp_settings_set_monitor_def_array_sorted)/\t\tif (monitor.is_primary \&\& (factor >= 100.0f) \&\& (factor <= 500.0f))\n\t\t\t(void)freerdp_settings_set_uint32(settings, FreeRDP_DesktopScaleFactor, static_cast<UINT32>(factor));\n$1/' "$SMON"
  grep -q "dm->pixel_density" "$SMON" && grep -q "dpi \* dens \* 100" "$SMON" && grep -q "FreeRDP_DesktopScaleFactor, static_cast" "$SMON" || echo "(initial-size patch did not fully match: check $SMON)"
  # FIX (tiny text in a window on Retina): for a fixed size FreeRDP told the PC 100 % at connect, and the real scale
  # only after the window was resized. Set the display's scale before connecting ...
  perl -0pi -e 's/(\tif \(!freerdp_settings_get_bool\(settings, FreeRDP_Fullscreen\) &&\n\t    !freerdp_settings_get_bool\(settings, FreeRDP_UseMultimon\)\)\n)\t\treturn TRUE;\n/$1\t{\n\t\tconst auto& wids = sdl->monitorIds();\n\t\tif (!wids.empty())\n\t\t{\n\t\t\tfloat wscale = SDL_GetDisplayContentScale(wids.front());\n\t\t\tif (auto dm = SDL_GetDesktopDisplayMode(wids.front()))\n\t\t\t\twscale *= dm->pixel_density;\n\t\t\tif ((wscale >= 1.0f) \&\& (wscale <= 5.0f))\n\t\t\t\t(void)freerdp_settings_set_uint32(settings, FreeRDP_DesktopScaleFactor, static_cast<UINT32>(wscale * 100.0f));\n\t\t}\n\t\treturn TRUE;\n\t}\n/' "$SMON"
  grep -q "wscale \* 100" "$SMON" || echo "(window scale patch did not match: check $SMON)"
  # ... and send the window's size and scale as soon as the PC can take them, not at the next resize.
  perl -0pi -e 's/(\tWLog_DBG\(TAG, "DisplayControlCapsPdu: setting the window as resizable"\);\n)/$1\tauto wmon = static_cast<const rdpMonitor*>(freerdp_settings_get_pointer_array(settings, FreeRDP_MonitorDefArray, 0));\n\tif (wmon \&\& (wmon->attributes.desktopScaleFactor >= 100))\n\t\t(void)sendResize();\n/' "$SDISP"
  grep -q "wmon->attributes" "$SDISP" || echo "(window resize patch did not match: check $SDISP)"
  # Closing the session window ends FreeRDP with the same exit code as a lost connection. Write a line to the log, so
  # that rusty-mstsc can tell the two apart (CLOSED_BY_USER in main.rs).
  SFRE="$SRC/client/SDL/SDL3/sdl_freerdp.cpp"
  perl -0pi -e 's/(\n(\t+)freerdp_abort_connect_context\(sdl->context\(\)\);)/\n$2WLog_Print(sdl->log, WLOG_INFO, "rusty-mstsc: session window closed by the user");$1/g' "$SFRE"
  [ "$(grep -c "session window closed by the user" "$SFRE")" = 2 ] || echo "(window-close patch did not match: check $SFRE)"
  # FIX: window is created with pixel width as points, so SDL centers it off-screen (x = -half). Re-center after resize.
  perl -0pi -e 's/(\t\(void\)SDL_SetWindowSize\(_window, w, h\);\n)/$1\t(void)SDL_SetWindowPosition(_window, startupX, startupY);\n/' "$SWIN"
  # FIX: a windowed size set on a window created fullscreen breaks the fullscreen transition (quarter screen). Skip it for fullscreen.
  perl -0pi -e 's/\t\(void\)SDL_SetWindowSize\(_window, w, h\);\n\t\(void\)SDL_SetWindowPosition\(_window, startupX, startupY\);\n/\tif (!(flags & SDL_WINDOW_FULLSCREEN))\n\t{\n\t\t(void)SDL_SetWindowSize(_window, w, h);\n\t\t(void)SDL_SetWindowPosition(_window, startupX, startupY);\n\t}\n/' "$SWIN"
  # FIX: the certificate / message popups are native alerts. sdl-freerdp is not the active app when they open, so
  # they appeared behind rusty-mstsc. Activate the app first. (dlsym: no extra link dependency.)
  DLGS="$SRC/client/SDL/SDL3/dialogs/sdl_dialogs.cpp"
  cat > "$SRC/client/SDL/SDL3/dialogs/rusty_activate.hpp" <<'HPP'
#pragma once
#if defined(__APPLE__)
#include <cstdint>
#include <initializer_list>
#include <dlfcn.h>
#include <dispatch/dispatch.h>
// Runs on the main thread while the alert is open: put the alert window above normal windows and order it
// front even though this process is not the active app (macOS refuses a background app's activate request).
static inline void rusty_front_cb(void*)
{
  auto getClass = reinterpret_cast<void* (*)(const char*)>(dlsym(RTLD_DEFAULT, "objc_getClass"));
  auto selReg = reinterpret_cast<void* (*)(const char*)>(dlsym(RTLD_DEFAULT, "sel_registerName"));
  auto msgSend = dlsym(RTLD_DEFAULT, "objc_msgSend");
  if (!getClass || !selReg || !msgSend)
    return;
  auto cls = getClass("NSApplication");
  if (!cls)
    return;
  auto app = reinterpret_cast<void* (*)(void*, void*)>(msgSend)(cls, selReg("sharedApplication"));
  if (!app)
    return;
  reinterpret_cast<void (*)(void*, void*, signed char)>(msgSend)(app, selReg("activateIgnoringOtherApps:"), 1);
  auto win = reinterpret_cast<void* (*)(void*, void*)>(msgSend)(app, selReg("modalWindow"));
  if (!win)
    return;
  reinterpret_cast<void (*)(void*, void*, long)>(msgSend)(win, selReg("setLevel:"), 3); /* NSFloatingWindowLevel */
  reinterpret_cast<void (*)(void*, void*)>(msgSend)(win, selReg("orderFrontRegardless"));
}
static inline void rusty_activate_app()
{
  rusty_front_cb(nullptr);
  for (int64_t ms : { 100, 300, 700, 1500 })
    dispatch_after_f(dispatch_time(DISPATCH_TIME_NOW, ms * 1000000LL), dispatch_get_main_queue(), nullptr, rusty_front_cb);
}
#else
static inline void rusty_activate_app()
{
}
#endif
HPP
  perl -0pi -e 's/(#include "sdl_connection_dialog\.hpp"\n)/$1#include "rusty_activate.hpp"\n/; s/(\tconst int rc = SDL_ShowMessageBox\(&data, &buttonid\);\n)/\trusty_activate_app();\n$1/g' "$DLGS"
  [ "$(grep -c "rusty_activate_app();" "$DLGS")" = 2 ] || echo "(popup-to-front patch did not match: check $DLGS)"
  PFX="$(brew --prefix openssl@3);$(brew --prefix sdl3);$(brew --prefix sdl3_ttf);$(brew --prefix sdl3_image);$(brew --prefix cjson)"
  cmake -S "$SRC" -B "$SRC/b" -G Ninja \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$VENDOR" -DCMAKE_PREFIX_PATH="$PFX" \
    -DCMAKE_OSX_DEPLOYMENT_TARGET=12.0 \
    -DBUILD_SHARED_LIBS=ON -DBUILTIN_CHANNELS=ON \
    -DWITH_CLIENT_SDL=ON -DWITH_CLIENT=ON -DWITH_X11=OFF -DWITH_WAYLAND=OFF \
    -DWITH_SERVER=OFF -DWITH_SHADOW=OFF -DWITH_PROXY=OFF -DWITH_SAMPLE=OFF -DWITH_MANPAGES=OFF \
    -DWITH_FFMPEG=OFF -DWITH_SWSCALE=OFF -DWITH_CAIRO=OFF -DWITH_FUSE=OFF \
    -DWITH_INTERNAL_MD4=ON -DWITH_INTERNAL_MD5=ON -DWITH_INTERNAL_RC4=ON \
    -DCHANNEL_URBDRC=OFF -DCHANNEL_URBDRC_CLIENT=OFF   # USB redirection (needs libusb) - not needed
  cmake --build "$SRC/b"
  cmake --install "$SRC/b"
  cp "$SRC/LICENSE" "$VENDOR/LICENSE"
  touch "$VENDOR/.stamp-nodialog-15"
fi
BIN="$(ls "$VENDOR"/bin/sdl*freerdp* | head -1)"

# ---- 2. rusty-mstsc ----
cargo build --release

# ---- 3. assemble .app ----
rm -rf "$APP"
HELPER="$APP/Contents/Helpers/rusty-session.app/Contents"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/freerdp" "$APP/Contents/Frameworks" "$HELPER/MacOS"
cp target/release/rusty-mstsc "$APP/Contents/MacOS/"
cp "$BIN" "$HELPER/MacOS/"
cp "$VENDOR/LICENSE" "$APP/Contents/Resources/freerdp/LICENSE"
cp assets/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cp assets/FONT-LICENSES.txt "$APP/Contents/Resources/FONT-LICENSES.txt"
FBIN="$HELPER/MacOS/$(basename "$BIN")"
cat > "$HELPER/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>rusty-mstsc session</string>
<key>CFBundleIdentifier</key><string>org.pirate585.rusty-mstsc.session</string>
<key>CFBundleExecutable</key><string>$(basename "$BIN")</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSUIElement</key><true/>
</dict></plist>
PLIST
# copy every dylib the FreeRDP client needs into Contents/Frameworks and rewrite load paths
dylibbundler -of -b -x "$FBIN" -d "$APP/Contents/Frameworks" -p "@executable_path/../../../../Frameworks/" \
  -s "$VENDOR/lib" -s "$(brew --prefix)/lib"
# ---- minimum macOS version, measured from the binaries ----
# Homebrew libraries (SDL3, openssl, ...) are built for the build machine's macOS, so the app can fail to start
# on older macOS even though FreeRDP is compiled for 12.0. Record the real minimum instead of a guess.
MIN_OS="12.0"
if command -v vtool >/dev/null; then
  for f in "$APP/Contents/MacOS/rusty-mstsc" "$FBIN" "$APP"/Contents/Frameworks/*.dylib; do
    [ -e "$f" ] || continue
    m="$(vtool -show-build "$f" 2>/dev/null | awk '$1=="minos"{print $2; exit}')"
    if [ -n "$m" ]; then
      MIN_OS="$(printf '%s\n%s\n' "$MIN_OS" "$m" | sort -V | tail -1)"
    fi
  done
else
  echo "WARN: vtool not found (install Xcode Command Line Tools); minimum macOS left at 12.0 and may be wrong"
fi
echo "--- minimum macOS measured from binaries: $MIN_OS"
if [ "$MIN_OS" != "12.0" ]; then
  echo "WARN: this build needs macOS $MIN_OS or newer, because the bundled Homebrew libraries require it."
  echo "      Older Macs will not launch it. Recorded as LSMinimumSystemVersion=$MIN_OS."
fi
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>rusty-mstsc</string>
<key>CFBundleDisplayName</key><string>rusty-mstsc</string>
<key>CFBundleIdentifier</key><string>org.pirate585.rusty-mstsc</string>
<key>CFBundleExecutable</key><string>rusty-mstsc</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundleVersion</key><string>$VER</string>
<key>CFBundleShortVersionString</key><string>$VER</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>$MIN_OS</string>
</dict></plist>
PLIST

# ---- 4. sanity checks + ad-hoc sign ----
echo "--- FreeRDP build config (BUILTIN_CHANNELS should be ON):"
"$FBIN" /buildconfig 2>&1 | grep -iE "builtin|channels" || echo "(not printed; test clipboard/drives/printers manually)"
echo "--- non-bundled library references (should be empty):"
otool -L "$FBIN" "$APP"/Contents/Frameworks/*.dylib | grep -E "/opt/homebrew|/usr/local|$VENDOR" || echo "(none)"
codesign --force --deep -s - "$APP"

# ---- 5. package for download: zip + dmg (drag to Applications) + checksums ----
ARCH="$(uname -m)"                                   # arm64 on Apple Silicon, x86_64 on Intel
PKG="$ROOT/dist/rusty-mstsc-$VER-macos-$ARCH"
rm -f "$PKG.zip" "$PKG.dmg" "$PKG.zip.sha256" "$PKG.dmg.sha256"
ditto -c -k --keepParent "$APP" "$PKG.zip"           # ditto keeps the signature and symlinks intact
STAGE="$(mktemp -d)"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -quiet -volname "rusty-mstsc $VER" -srcfolder "$STAGE" -ov -format UDZO "$PKG.dmg"
rm -rf "$STAGE"
( cd "$ROOT/dist" && for f in "$(basename "$PKG").zip" "$(basename "$PKG").dmg"; do shasum -a 256 "$f" > "$f.sha256"; done )
echo "built:   $APP"
echo "release: $PKG.dmg   (open it, drag rusty-mstsc to Applications)"
echo "         $PKG.zip   (unzip, move rusty-mstsc.app to /Applications)"
echo "note:    ad-hoc signed, not notarized. On a Mac that DOWNLOADED it, first launch is blocked by Gatekeeper:"
echo "         System Settings > Privacy & Security > Open Anyway, or: xattr -dr com.apple.quarantine /Applications/rusty-mstsc.app"
echo "run locally: open \"$APP\"   (do NOT run target/release/rusty-mstsc directly: that opens Terminal)"