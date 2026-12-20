{
  description = "Build a cargo workspace";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    crane.url = "github:ipetkov/crane";
    flake-utils.url = "github:numtide/flake-utils";
    android.url = "github:tadfisher/android-nixpkgs";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    advisory-db = {
      url = "github:rustsec/advisory-db";
      flake = false;
    };
  };

  outputs = {
    self,
    nixpkgs,
    crane,
    android,
    rust-overlay,
    flake-utils,
    advisory-db,
    ...
  }:
    flake-utils.lib.eachDefaultSystem (
      system: let
        pkgs = nixpkgs.legacyPackages.${system};

        inherit (pkgs) lib;

        craneLib = crane.mkLib pkgs;
        sqlFilter = path: _type:
          (builtins.match ".*\\.sql$" path != null)
          || (builtins.match ".*/\\.sqlx(/.*)?$" path != null);
        src = lib.cleanSourceWith {
          src = ./.;
          filter = path: type:
            (sqlFilter path type) || (craneLib.filterCargoSources path type);
        };

        commonArgs = {
          inherit src;
          strictDeps = true;

          buildInputs =
            [
              # Add additional build inputs here
            ]
            ++ lib.optionals pkgs.stdenv.hostPlatform.isDarwin [
              pkgs.libiconv
            ];

          SQLX_OFFLINE = "true";
        };

        cargoArtifacts = craneLib.buildDepsOnly commonArgs;

        individualCrateArgs =
          commonArgs
          // {
            inherit cargoArtifacts;
            inherit (craneLib.crateNameFromCargoToml {inherit src;}) version;
            # NB: we disable tests since we'll run them all via cargo-nextest
            doCheck = false;
          };

        fileSetForCrate = crate:
          lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./.sqlx
              (lib.fileset.maybeMissing (crate + "/migrations"))
              (craneLib.fileset.commonCargoSources ./crates/contexta-common)
              (craneLib.fileset.commonCargoSources ./crates/contexta-hack)
              (craneLib.fileset.commonCargoSources crate)
            ];
          };

        # Build the top-level crates of the workspace as individual derivations.
        # This allows consumers to only depend on (and build) only what they need.
        # Though it is possible to build the entire workspace as a single derivation,
        # so this is left up to you on how to organize things
        #
        # Note that the cargo workspace must define `workspace.members` using wildcards,
        # otherwise, omitting a crate (like we do below) will result in errors since
        # cargo won't be able to find the sources for all members.
        contexta-server = craneLib.buildPackage (
          individualCrateArgs
          // {
            pname = "contexta-server";
            cargoExtraArgs = "-p contexta-server";
            src = fileSetForCrate ./crates/contexta-server;
          }
        );

        rustupShim = pkgs.writeShellScriptBin "rustup" ''
          set -euo pipefail
          host="$(rustc -vV | awk '/^host:/ { print $2 }')"
          sysroot="$(rustc --print sysroot)"
          case "''${1:-}" in
            toolchain)
              echo "stable-''${host} (default)"
              ;;
            target)
              if [ -d "''${sysroot}/lib/rustlib" ]; then
                for dir in "''${sysroot}/lib/rustlib/"*; do
                  if [ -d "''${dir}/lib" ]; then
                    basename "''${dir}"
                  fi
                done
              else
                echo "''${host}"
              fi
              ;;
            run)
              shift 2
              exec "$@"
              ;;
            *)
              exit 0
              ;;
          esac
        '';

        hasAndroidSdk = builtins.hasAttr system android.sdk;

        androidPkgs = import nixpkgs {
          inherit system;
          config.allowUnfree = true;
          overlays = [(import rust-overlay)];
        };

        androidNdkVersion = "28.2.13676358";

        androidSdk = android.sdk.${system} (
          sdkPkgs:
            with sdkPkgs; [
              build-tools-35-0-0
              build-tools-36-0-0
              cmdline-tools-latest
              cmake-3-22-1
              platform-tools
              platforms-android-34
              platforms-android-35
              platforms-android-36
              ndk-28-2-13676358
            ]
        );

        androidRustToolchain = androidPkgs.rust-bin.stable.latest.default.override {
          targets = ["aarch64-linux-android"];
        };

        androidJdk = androidPkgs.jdk17;
      in {
        checks = {
          # Build the crates as part of `nix flake check` for convenience
          inherit contexta-server;

          # Run clippy (and deny all warnings) on the workspace source,
          # again, reusing the dependency artifacts from above.
          #
          # Note that this is done as a separate derivation so that
          # we can block the CI if there are issues here, but not
          # prevent downstream consumers from building our crate by itself.
          contexta-clippy = craneLib.cargoClippy (
            commonArgs
            // {
              inherit cargoArtifacts;
              cargoClippyExtraArgs = "--all-targets -- --deny warnings";
            }
          );

          contexta-doc = craneLib.cargoDoc (
            commonArgs
            // {
              inherit cargoArtifacts;
              # This can be commented out or tweaked as necessary, e.g. set to
              # `--deny rustdoc::broken-intra-doc-links` to only enforce that lint
              env.RUSTDOCFLAGS = "--deny warnings";
            }
          );

          # Check formatting
          contexta-fmt = craneLib.cargoFmt {
            inherit src;
          };

          contexta-toml-fmt = craneLib.taploFmt {
            src = pkgs.lib.sources.sourceFilesBySuffices src [".toml"];
            taploExtraArgs = "--config ./taplo.toml";
          };

          # Audit dependencies
          contexta-audit = craneLib.cargoAudit {
            inherit src advisory-db;
          };

          # Audit licenses
          contexta-deny = craneLib.cargoDeny {
            inherit src;
          };

          # Run tests with cargo-nextest
          # Consider setting `doCheck = false` on other crate derivations
          # if you do not want the tests to run twice
          contexta-nextest = craneLib.cargoNextest (
            commonArgs
            // {
              inherit cargoArtifacts;
              partitions = 1;
              partitionType = "count";
              cargoNextestPartitionsExtraArgs = "--no-tests=pass";
            }
          );

          # Ensure that cargo-hakari is up to date
          contexta-hakari = craneLib.mkCargoDerivation {
            inherit src;
            pname = "contexta-hakari";
            cargoArtifacts = null;
            doInstallCargoArtifacts = false;

            buildPhaseCargoCommand = ''
              cargo hakari generate --diff  # workspace-hack Cargo.toml is up-to-date
              cargo hakari manage-deps --dry-run  # all workspace crates depend on workspace-hack
              cargo hakari verify
            '';

            nativeBuildInputs = [
              pkgs.cargo-hakari
            ];
          };
        };

        packages =
          {
            inherit contexta-server;
          }
          // lib.optionalAttrs hasAndroidSdk {
            android-sdk = androidSdk;
          };

        apps = {
          contexta-server = flake-utils.lib.mkApp {
            drv = contexta-server;
          };
        };

        devShells =
          {
            default = craneLib.devShell {
              # Inherit inputs from checks.
              checks = self.checks.${system};

              # Extra inputs can be added here; cargo and rustc are provided by default.
              packages =
                [
                  pkgs.cargo-hakari
                  pkgs.cargo-ndk
                  pkgs.sqlx-cli
                  pkgs.flutter
                  pkgs.flutter_rust_bridge_codegen
                  pkgs.jq
                  pkgs.curl
                  rustupShim
                ]
                ++ lib.optionals pkgs.stdenv.hostPlatform.isLinux [
                  pkgs.pkg-config
                  pkgs.libsecret
                  pkgs.jsoncpp
                  pkgs.gst_all_1.gstreamer
                  pkgs.gst_all_1.gst-plugins-base
                  pkgs.gst_all_1.gst-plugins-good
                  pkgs.gst_all_1.gst-plugins-bad
                  pkgs.gst_all_1.gst-plugins-ugly
                  pkgs.pulseaudio
                  pkgs.ffmpeg
                ];
            };
          }
          // lib.optionalAttrs hasAndroidSdk {
            android = androidPkgs.mkShell {
              name = "contexta-android";

              packages = [
                androidSdk
                androidJdk
                androidRustToolchain
                androidPkgs.flutter
                androidPkgs.gradle
                androidPkgs.cargo-ndk
                androidPkgs.scrcpy
                androidPkgs.jq
                androidPkgs.curl
                androidPkgs.unzip
                rustupShim
              ];

              ANDROID_HOME = "${androidSdk}/share/android-sdk";
              ANDROID_SDK_ROOT = "${androidSdk}/share/android-sdk";
              ANDROID_NDK_ROOT = "${androidSdk}/share/android-sdk/ndk/${androidNdkVersion}";
              ANDROID_NDK_HOME = "${androidSdk}/share/android-sdk/ndk/${androidNdkVersion}";
              JAVA_HOME = "${androidJdk.home}";

              shellHook = ''
                export PATH="${androidSdk}/share/android-sdk/platform-tools:${androidSdk}/share/android-sdk/cmdline-tools/latest/bin:$PATH"
              '';
            };
          };
      }
    );
}
