{
  lib,
  rustPlatform,
  pkg-config,
  makeWrapper,
  addDriverRunpath,
  linux-wallpaperengine,
  wayland,
  libxkbcommon,
  vulkan-loader,
  libGL,
  libx11,
  libxcb,
  fontconfig,
  freetype,
}:

let
  # The same list as devenv.nix. GPUI loads several of these at run time.
  runtimeLibs = [
    wayland
    libxkbcommon
    vulkan-loader
    libGL
    libx11
    libxcb
    fontconfig
    freetype
  ];
in
rustPlatform.buildRustPackage {
  pname = "lwe-gpui";
  version = (lib.importTOML ./Cargo.toml).package.version;

  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./build.rs
      ./src
      ./assets
    ];
  };

  cargoLock.lockFile = ./Cargo.lock;

  # nixpkgs' cargo hook otherwise tells -sys crates to use system libraries. aws-lc-sys then
  # fails for lack of an AWS-LC. Build the bundled copy, as a plain `cargo build` does.
  dontCargoUseSystemLibs = true;

  nativeBuildInputs = [
    pkg-config
    makeWrapper
  ];
  buildInputs = runtimeLibs;

  # CI runs the tests; skipping them here keeps `nix run` shorter.
  doCheck = false;

  postInstall = ''
    # The Steamworks library comes with the crate. build.rs makes the binary look next to itself.
    steam_api=$(find target -name libsteam_api.so -path '*steamworks-sys*' -print -quit)
    install -Dm755 "$steam_api" $out/bin/libsteam_api.so
    # The application menu entry and its icon.
    install -Dm644 assets/lwe-gpui.desktop $out/share/applications/lwe-gpui.desktop
    install -Dm644 assets/lwe-gpui.svg $out/share/icons/hicolor/scalable/apps/lwe-gpui.svg

    # Suffix, so a linux-wallpaperengine already on your PATH is preferred.
    wrapProgram $out/bin/lwe-gpui \
      --suffix PATH : ${lib.makeBinPath [ linux-wallpaperengine ]} \
      --set LWE_GPUI_LAUNCHER $out/bin/lwe-gpui
  '';

  # An rpath, not LD_LIBRARY_PATH, so these libraries do not leak into the renderer.
  postFixup = ''
    patchelf --add-rpath ${lib.makeLibraryPath runtimeLibs}:${addDriverRunpath.driverLink}/lib \
      $out/bin/.lwe-gpui-wrapped
  '';

  meta = {
    description = "GPUI front end for linux-wallpaperengine";
    homepage = "https://github.com/ClementBobin/lwe-gpui";
    mainProgram = "lwe-gpui";
    platforms = [ "x86_64-linux" ];
  };
}
