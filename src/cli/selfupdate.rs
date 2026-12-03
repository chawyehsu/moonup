use clap::Parser;
use miette::IntoDiagnostic;
use std::env;
use std::path::PathBuf;
use tokio::io::AsyncReadExt;

use crate::archive;
use crate::session::Session;
use crate::utils::{self, exe_name};

/// Update Moonup to the latest version
#[derive(Parser, Debug)]
pub struct Args {}

pub async fn execute(_: Args, session: &Session) -> miette::Result<()> {
    let current_version = env!("CARGO_PKG_VERSION");

    let updater = self_update::backends::github::Update::configure()
        .repo_owner("chawyehsu")
        .repo_name("moonup")
        .bin_name(env!("CARGO_PKG_NAME"))
        .current_version(current_version)
        .auth_token_from_env()
        .build_async()
        .into_diagnostic()?
        .get_latest_release_async()
        .await
        .into_diagnostic()?;
    let latest_release = updater
        .latest()
        .ok_or_else(|| miette::miette!("No latest release found"))?;

    let is_greater =
        self_update::version::bump_is_greater(current_version, latest_release.version())
            .ok()
            .unwrap_or(false);

    // Environment variable to force self-update for testing purposes
    let env_test_trigger = std::env::var("MOONUP_TEST_FORCE_SELFUPDATE").is_ok();

    if !is_greater && !env_test_trigger {
        println!("moonup is already up-to-date");
        return Ok(());
    }

    println!(
        "Updating moonup: {} -> {}",
        current_version,
        latest_release.version()
    );

    let assets = latest_release
        .assets()
        .iter()
        .filter(|a| a.name().contains(self_update::get_target()))
        .collect::<Vec<_>>();

    tracing::trace!("moonup assets: {:?}", assets);
    assert_eq!(assets.len(), 2, "expected two assets");

    let client = session.http_client();
    let temp_dir = tempfile::TempDir::with_prefix("moonup").into_diagnostic()?;

    let mut sha256_actual = String::new();
    let mut sha256_expected = String::new();

    let extract_to = temp_dir.path();

    for asset in assets {
        let url = format!(
            "https://github.com/chawyehsu/moonup/releases/download/v{}/{}",
            latest_release.version(),
            asset.name()
        );
        let url = url::Url::parse(url.as_str()).into_diagnostic()?;
        tracing::debug!("downloading {} from {}", asset.name(), url);

        let mut reader = utils::url_to_reader(url, &client, None).await?;

        if asset.name().ends_with(".sha256") {
            let mut content = String::new();
            reader
                .read_to_string(&mut content)
                .await
                .into_diagnostic()?;
            sha256_expected = content.trim().to_ascii_lowercase();
        } else {
            let bundle = extract_to.join(asset.name());
            let sha256 = crate::fs::save_file(reader, &bundle).await?;
            sha256_actual = hex::encode(sha256);

            tracing::debug!("extracting bundle to {}", extract_to.display());
            let reader = utils::path_to_reader(&bundle).await?;
            if asset.name().ends_with(".zip") {
                archive::extract_zip(reader, extract_to).await?;
            } else {
                archive::extract_tar_gz(reader, extract_to).await?;
            }
        }
    }

    assert_eq!(sha256_actual, sha256_expected, "SHA256 checksum mismatch");

    let args = env::args_os().collect::<Vec<_>>();
    for bin in ["moonup", "moonup-shim"] {
        let name = exe_name(bin);
        let src = extract_to.join(&name);
        let dst = env::current_exe()
            .unwrap_or_else(|_| PathBuf::from(&args[0]))
            .with_file_name(name);

        utils::replace_exe(&src, &dst)?;
    }
    Ok(())
}
