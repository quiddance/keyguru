use anyhow::{Context, Result, ensure};
use std::{
    fs,
    os::unix::{
        fs::{FileTypeExt, MetadataExt, PermissionsExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
};
use tokio::net::UnixListener;

pub fn private_directory(path: &Path) -> Result<()> {
    if !path.exists() {
        fs::create_dir_all(path)?;
    }
    let metadata = fs::symlink_metadata(path)?;
    ensure!(
        metadata.is_dir() && !metadata.file_type().is_symlink(),
        "Service directory must be an ordinary directory"
    );
    ensure!(
        metadata.uid() == unsafe { libc::geteuid() },
        "Service directory belongs to another user"
    );
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

pub struct SocketFile {
    path: PathBuf,
    inode: u64,
}
impl SocketFile {
    pub fn bind(path: &Path) -> Result<(UnixListener, Self)> {
        ensure!(
            path.as_os_str().len() < 104,
            "Unix socket path is too long: {}",
            path.display()
        );
        if let Ok(metadata) = fs::symlink_metadata(path) {
            ensure!(
                metadata.file_type().is_socket() && metadata.uid() == unsafe { libc::geteuid() },
                "Refusing to replace a file or another user's socket: {}",
                path.display()
            );
            match UnixStream::connect(path) {
                Ok(_) => anyhow::bail!(
                    "Socket is already in use. Stop the other KeyGuru or Keymapp service: {}",
                    path.display()
                ),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound
                    ) =>
                {
                    fs::remove_file(path)?
                }
                Err(e) => return Err(e).context("Could not check existing socket"),
            }
        }
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        let inode = fs::symlink_metadata(path)?.ino();
        Ok((
            listener,
            Self {
                path: path.into(),
                inode,
            },
        ))
    }
}
impl Drop for SocketFile {
    fn drop(&mut self) {
        if fs::symlink_metadata(&self.path).is_ok_and(|m| m.ino() == self.inode) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn never_unlink_another_listener_or_regular_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("api.sock");
        let (_listener, guard) = SocketFile::bind(&path).unwrap();
        assert!(SocketFile::bind(&path).is_err());
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        drop(guard);
        assert!(!path.exists());
        fs::write(&path, "keep me").unwrap();
        assert!(SocketFile::bind(&path).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "keep me");
    }
}
