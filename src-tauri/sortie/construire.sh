set -euo pipefail
cd "$(dirname "$0")/../.."

if [ -n "${RUST:-}" ]; then
  rustup toolchain install "$RUST" --profile minimal --target x86_64-pc-windows-msvc
  rustup default "$RUST"
fi

npm ci --prefix ui
npm run build --prefix ui
npm ci --prefix src-tauri/sortie --ignore-scripts

chemin() { if command -v cygpath > /dev/null; then cygpath -w "$1"; else echo "$1"; fi; }
racine_vue=$(chemin "$PWD")
cargo_vu=$(chemin "${CARGO_HOME:-$HOME/.cargo}")
maison_vue=$(chemin "$HOME")
sep=$'\x1f'
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$maison_vue=outils${sep}--remap-path-prefix=$cargo_vu=deps${sep}--remap-path-prefix=$racine_vue=source"

outil=src-tauri/sortie/node_modules/@tauri-apps/cli/tauri.js
racine=$PWD
produit=${CARGO_TARGET_DIR:-$racine/target}${CIBLE:+/$CIBLE}/release
rm -rf sortie "$produit/bundle"
(cd src-tauri && node "$racine/$outil" build --ci --no-sign --bundles nsis ${CIBLE:+--target "$CIBLE"} -- --locked)

nom=$(node -p 'require("./src-tauri/tauri.conf.json").productName')
mkdir -p sortie/portable
node src-tauri/sortie/sans-chemin.mjs "$produit/$nom.exe" "$racine_vue" "$cargo_vu" "$maison_vue"
cp "$produit/$nom.exe" src-tauri/steam/steam_api64.dll NOTICE.md THIRD-PARTY-LICENSES.txt sortie/portable/
if [[ "${CIBLE:-}" == *-gnu ]]; then cp "$produit/WebView2Loader.dll" sortie/portable/; fi
cp LICENSE sortie/portable/LICENSE.txt
cp src-tauri/sortie/portable/* sortie/portable/
node src-tauri/sortie/portable.mjs sortie/portable sortie
rm -r sortie/portable
cp "$produit/bundle/nsis/"*-setup.exe sortie/
ls -l sortie
