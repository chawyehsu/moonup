use assert_fs::prelude::*;
use moonup::archive::{extract_tar_gz, extract_zip};

use crate::util;

#[tokio::test]
async fn test_archive_zip_extraction() {
    util::apply_common_filters!();

    let tempdir = assert_fs::TempDir::new().unwrap();

    let zip = include_bytes!("../fixtures/archive/test.zip");

    let reader = tokio::io::BufReader::new(zip.as_ref());
    extract_zip(reader, tempdir.path())
        .await
        .expect("should extract zip");

    tempdir
        .child("hello.txt")
        .assert(predicates::path::exists());
}

#[tokio::test]
async fn test_archive_tar_gz_extraction() {
    util::apply_common_filters!();

    let tempdir = assert_fs::TempDir::new().unwrap();

    let tar_gz = include_bytes!("../fixtures/archive/test.tar.gz");

    let reader = tokio::io::BufReader::new(tar_gz.as_ref());
    extract_tar_gz(reader, tempdir.path())
        .await
        .expect("should extract tar.gz");

    tempdir
        .child("world.txt")
        .assert(predicates::path::exists());
}
