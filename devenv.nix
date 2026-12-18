{ pkgs, lib, ... }:

let
  # Loaded at run time by GPUI, so they must be on LD_LIBRARY_PATH.
  runtimeLibs = with pkgs; [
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
{
  languages.rust = {
    enable = true;
    channel = "stable";
  };

  packages = runtimeLibs ++ [ pkgs.pkg-config ];

  env.LD_LIBRARY_PATH = lib.makeLibraryPath runtimeLibs;

  scripts.dev.exec = "cargo run";

  enterTest = "cargo build";
}
