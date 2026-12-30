{ fetchFromGitHub, niri }:
niri.overrideAttrs (old: {
  version = "26.12";
  src = fetchFromGitHub {
    inherit (old.src) owner repo;
    tag = "v26.12";
    hash = "sha256-wEZbbqNJKD1faBXwjys5UPa6My0rahSmk6VC/nAy2A0=";
  };
  cargoPatches = (old.cargoPatches or [ ]) ++ [ ./cargo.patch ];
  cargoHash = "sha256-8cYFiW/xff6b/hFwY/AwQR+laQh6SEt9MhF3hO3YGQA=";
  patches = (old.patches or [ ]) ++ [ ./cargo.patch ./drm-leasing.patch ]; 
})
