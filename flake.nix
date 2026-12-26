{
  description = "GPUI front end for linux-wallpaperengine";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      # The only system this has been set up for.
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      lwe-gpui = pkgs.callPackage ./package.nix { };
    in
    {
      packages.${system} = {
        inherit lwe-gpui;
        default = lwe-gpui;
      };

      apps.${system}.default = {
        type = "app";
        program = "${lwe-gpui}/bin/lwe-gpui";
        meta.description = lwe-gpui.meta.description;
      };
    };
}
