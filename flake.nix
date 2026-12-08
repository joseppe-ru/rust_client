{
  description = "Home Assistant Rust TUI & Daemon";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
    in
    {
      packages.${system}.default = pkgs.rustPlatform.buildRustPackage {
        pname = "ha_client";
        version = "1.0.0";
        src = ./ha_client;

        cargoLock = {
          lockFile = ./ha_client/Cargo.lock;
        };
	nativeBuildInputs = [ pkgs.pkg-config ];
	buildInputs = [ pkgs.openssl ];
        buildType = "release";

        postInstall = ''
          mv $out/bin/tui $out/bin/ha-tui
        '';
      };

      # Das fertige Modul für Home Manager
      homeManagerModules.default = { config, lib, pkgs, ... }:
        let
          cfg = config.services.ha-client;
          pkg = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
        in
        {
          options.services.ha-client.enable = lib.mkEnableOption "Home Assistant Rust TUI & Daemon";

          config = lib.mkIf cfg.enable {
            # Macht 'ha-tui' im PATH verfügbar
            home.packages = [ pkg ];

            # Erstellt und startet den User-Service automatisch
            systemd.user.services.ha-client = {
              Unit = {
                Description = "Home Assistant Rust Client Daemon";
                After = [ "network-online.target" ];
              };
              Service = {
                ExecStart = "${pkg}/bin/daemon";
                EnvironmentFile = "-/etc/ha-client/ha-client.env";
                Restart = "on-failure";
                RestartSec = "5s";
              };
              Install = {
                WantedBy = [ "default.target" ];
              };
            };
          };
        };
    };
}
