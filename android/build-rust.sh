#!/usr/bin/env bash
# Compile le moteur Rust pour Android. Appelé par Gradle : build-rust.sh SORTIE ABI...
set -euo pipefail
cd "$(dirname "$0")/rust"
out=${1//\\//}; shift
ndk=${ANDROID_NDK_HOME:-$(ls -d "${ANDROID_HOME//\\//}"/ndk/* | sort -V | tail -1)}
bin=$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin)
for abi in "$@"; do
  case $abi in
    arm64-v8a) target=aarch64-linux-android; cc=aarch64-linux-android26-clang ;;
    armeabi-v7a) target=armv7-linux-androideabi; cc=armv7a-linux-androideabi26-clang ;;
    x86_64) target=x86_64-linux-android; cc=x86_64-linux-android26-clang ;;
    *) echo "ABI inconnue : $abi" >&2; exit 1 ;;
  esac
  ar=llvm-ar
  if [ -f "$bin/$cc.cmd" ]; then cc=$cc.cmd; ar=llvm-ar.exe; fi
  key=${target//-/_}
  export "CC_$key=$bin/$cc" "AR_$key=$bin/$ar" "CARGO_TARGET_${key^^}_LINKER=$bin/$cc"
  # Pages de 16 Ko : exigées par les téléphones récents.
  export "CARGO_TARGET_${key^^}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384"
  cargo build --release --locked --target "$target"
  mkdir -p "$out/$abi"
  cp "target/$target/release/libpockettorrent.so" "$out/$abi/"
done
