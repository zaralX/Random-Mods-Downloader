use std::{
    env,
    fs,
    path::{Path},
    io::Read,
};

use rand::{Rng, rng};
use rand::distr::Alphanumeric;
use reqwest::blocking::get;
use serde::Deserialize;
use sha2::{Digest, Sha512};
use std::io::{self, Write};
use std::path::PathBuf;

#[derive(Deserialize)]
struct ConfigEntry {
    path: String,
    url: String,
}

#[derive(Deserialize)]
struct Manifest {
    mods: Vec<ModEntry>,
    configs: Option<Vec<ConfigEntry>>,
}

#[derive(Deserialize)]
struct ModEntry {
    name: String,
    project_id: String,
    url: String,
    sha512: String,
}

fn random_name() -> String {
    rng()
        .sample_iter(&Alphanumeric)
        .take(12)
        .map(char::from)
        .collect::<String>() + ".jar"
}

fn file_hash(path: &Path) -> String {
    let mut file = fs::File::open(path).unwrap();
    let mut hasher = Sha512::new();
    let mut buf = [0u8; 8192];

    while let Ok(n) = file.read(&mut buf) {
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }

    hex::encode(hasher.finalize())
}

fn main() {
    let result = std::panic::catch_unwind(|| {
        run();
    });

    if result.is_err() {
        println!("\nПроизошла критическая ошибка");
    }

    wait_exit();
}

fn run() {
    let exe = env::current_exe().unwrap();
    let mods_dir = exe.parent().unwrap();

    let exe_dir = exe.parent().unwrap();
    let my_dir = exe_dir.join("my");

    if !my_dir.exists() {
        fs::create_dir_all(&my_dir).unwrap();
    }

    if mods_dir.file_name().unwrap() != "mods" {
        println!("Запускать нужно из .minecraft/mods");
        return;
    }

    let mc_dir = mods_dir.parent().unwrap();
    if !mc_dir.join("saves").exists() {
        println!("Это не папка Minecraft");
        return;
    }

    println!("Папка игры подтверждена");

    let manifest: Manifest = get(
        "https://s3.twcstorage.ru/baa7cfb5-df5d61b5-501e-468c-abdc-9e49051a703c/random_mods/manifest.json"
    )
        .unwrap()
        .json()
        .unwrap();

    let mut existing = Vec::new();

    for file in fs::read_dir(mods_dir).unwrap() {
        let path = file.unwrap().path();
        if path.extension().map(|e| e == "jar").unwrap_or(false) {
            existing.push((path.clone(), file_hash(&path)));
        }
    }

    let my_jars = collect_jars_with_hash(&my_dir);
    let my_hashes: Vec<String> = my_jars.iter().map(|(_, h)| h.clone()).collect();

    for (path, hash) in &existing {
        if my_hashes.contains(hash) {
            continue;
        }

        if !manifest.mods.iter().any(|m| m.sha512 == *hash) {
            println!("Удалён лишний мод {:?}", path.file_name().unwrap());
            fs::remove_file(path).unwrap();
        }
    }

    for m in manifest.mods {
        if existing.iter().any(|(_, h)| *h == m.sha512) {
            continue;
        }

        println!("Скачивание {}", m.name);

        let url = format!(
            "{}", m.url
        );

        let bytes = get(&url).unwrap().bytes().unwrap();
        let name = random_name();
        let path = mods_dir.join(name);
        fs::write(&path, &bytes).unwrap();

        let hash = file_hash(&path);
        if hash != m.sha512 {
            println!("Хэш не совпал, файл удалён");
            println!("{}", hash);
            println!("{}", m.sha512);
            // fs::remove_file(path).unwrap();
        }
    }

    println!("Моды обновлены");

    if let Some(configs) = manifest.configs {
        install_configs(configs, mods_dir);
        println!("Конфигурации обновлены");
    }

    let mut exe_jars = collect_jars_with_hash(exe_dir);
    let exe_hashes: Vec<String> = exe_jars.iter().map(|(_, h)| h.clone()).collect();

    for (my_path, my_hash) in my_jars {
        if exe_hashes.contains(&my_hash) {
            continue;
        }

        let target = exe_dir.join(
            my_path.file_name().unwrap()
        );

        fs::copy(&my_path, &target).unwrap();
        println!("Добавлен пользовательский jar {:?}", target.file_name().unwrap());
    }
}

fn wait_exit() {
    print!("\nНажмите Enter для выхода...");
    io::stdout().flush().ok();
    let _ = io::stdin().read_line(&mut String::new());
}

fn install_configs(configs: Vec<ConfigEntry>, mods_dir: &Path) {
    for cfg in configs {
        println!("Обновление конфига {}", cfg.path);

        let target_path = mods_dir.join(&cfg.path);

        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent).unwrap();
        }

        let response = get(&cfg.url).unwrap().bytes().unwrap();

        let final_path = if target_path.is_dir() || cfg.path.ends_with('/') {
            let filename = cfg
                .url
                .split('/')
                .last()
                .unwrap();

            target_path.join(filename)
        } else {
            target_path
        };

        fs::write(&final_path, &response).unwrap();
    }
}

fn collect_jars_with_hash(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();

    if !dir.exists() {
        return out;
    }

    for file in fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        if path.extension().map(|e| e == "jar").unwrap_or(false) {
            out.push((path.clone(), file_hash(&path)));
        }
    }

    out
}
