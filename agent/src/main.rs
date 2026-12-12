use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();

    if args.len() != 4 {
        eprintln!("usage: rovelle-agent <rovelle-bin> <store> <revision> <revisions_dir>");
        std::process::exit(2);
    }

    let rovelle_bin = Path::new(&args[0]);
    let store = Path::new(&args[1]);
    let revision = match args[2].to_str() {
        Some(text) => text,
        None => {
            eprintln!("ID ревизии должен быть текстом");
            std::process::exit(2);
        }
    };
    let correct_length = revision.len() == 64;
    let hex_chars = revision
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));

    if !correct_length || !hex_chars {
        eprintln!("ID ревизии должен содержать 64 символа: цифры 0–9 и буквы a–f");
        std::process::exit(2);
    }

    let revisions_dir = Path::new(&args[3]);

    let result = reconcile_once(rovelle_bin, store, revision, revisions_dir);

    match result {
        Ok(PrepareOutcome::Prepared) => println!("prepared {revision}"),
        Ok(PrepareOutcome::AlreadyPrepared) => println!("already prepared {revision}"),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

enum PrepareOutcome {
    Prepared,
    AlreadyPrepared,
}

fn prepare_revision(
    rovelle_bin: &Path,
    store: &Path,
    revision: &OsStr,
    target: &Path,
) -> Result<(), String> {
    let mut command = Command::new(rovelle_bin);
    command
        .arg("manifest")
        .arg("restore")
        .arg(store)
        .arg(revision)
        .arg(target);

    match command.status() {
        Ok(status) => {
            if status.success() {
                Ok(())
            } else {
                Err(format!("C CLI завершился со статусом {status}"))
            }
        }
        Err(error) => Err(format!("Не удалось запустить C CLI: {error}")),
    }
}

fn verify_revision(
    rovelle_bin: &Path,
    store: &Path,
    revision: &OsStr,
    target: &Path,
) -> Result<(), String> {
    let status = Command::new(rovelle_bin)
        .arg("manifest")
        .arg("verify")
        .arg(store)
        .arg(revision)
        .arg(target)
        .status()
        .map_err(|error| format!("Не удалось запустить C CLI: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "Проверка подготовленного релиза завершилась со статусом {status}"
        ))
    }
}

fn reconcile_once(
    rovelle_bin: &Path,
    store: &Path,
    revision: &str,
    revisions_dir: &Path,
) -> Result<PrepareOutcome, String> {
    let release_dir = revisions_dir.join(revision);

    match fs::symlink_metadata(&release_dir) {
        Ok(info) if info.file_type().is_dir() => {
            verify_revision(rovelle_bin, store, OsStr::new(revision), &release_dir)?;
            Ok(PrepareOutcome::AlreadyPrepared)
        }
        Ok(_) => Err(format!("Путь занят: {}", release_dir.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let staging_dir = revisions_dir.join(format!(".preparing-{revision}"));
            fs::create_dir(&staging_dir).map_err(|error| error.to_string())?;
            let staging_release = staging_dir.join("release");
            let preparation =
                prepare_revision(rovelle_bin, store, OsStr::new(revision), &staging_release);

            let result = match preparation {
                Ok(()) => fs::rename(&staging_release, &release_dir)
                    .map_err(|error| format!("Не удалось разместить релиз: {error}")),
                Err(error) => Err(error),
            };
            let cleanup = fs::remove_dir_all(&staging_dir)
                .map_err(|error| format!("Не удалось очистить {}: {error}", staging_dir.display()));

            match (result, cleanup) {
                (Ok(()), Ok(())) => Ok(PrepareOutcome::Prepared),
                (Err(error), Ok(())) => Err(error),
                (Ok(()), Err(error)) => Err(error),
                (Err(error), Err(cleanup_error)) => Err(format!("{error}\n{cleanup_error}")),
            }
        }
        Err(error) => Err(format!(
            "Не удалось проверить {}: {error}",
            release_dir.display()
        )),
    }
}
