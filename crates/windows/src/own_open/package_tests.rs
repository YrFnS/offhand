//! Which packaged apps are ordinary desktop programs. The manifests are made
//! up and in a folder of the test's own, but for one test that is run by
//! hand and reads those of the real Start menu. Nothing is started.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use offhand_core::config::OwnDesktop;
use offhand_core::error::ErrorCode;

use super::package::{in_folder, named};
use super::{Program, opens, started};
use crate::open::{apps, on_shell_thread};
use crate::own_open::{chosen, read};

/// What is said of an app with another entry point than `open` starts.
const OTHER_POINT: &str = "its entry point is not that of an ordinary desktop program";

/// A folder with a manifest in it, gone when it is dropped.
struct Package(PathBuf);

impl Package {
    fn holding(called: &str, manifest: &str) -> Self {
        let name = format!("offhand-package-{called}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).expect("a folder is made");
        fs::write(folder.join("AppxManifest.xml"), manifest).expect("a manifest is written");
        Self(folder)
    }

    fn app(&self, id: &str) -> Result<Program, (ErrorCode, String)> {
        let folder = self.0.to_string_lossy();
        in_folder("Some App", &folder, id).map_err(|error| (error.code, error.message))
    }

    /// What the refusal of the app `id` says.
    fn refused(&self, id: &str) -> String {
        let (code, said) = self.app(id).unwrap_err();
        assert_eq!(code, ErrorCode::Unsupported, "{id}");
        assert!(said.starts_with("`Some App` is a packaged app"), "{said}");
        assert!(said.contains("on the person's desktop"), "{said}");
        assert!(said.contains("nothing was started"), "{said}");
        said
    }
}

impl Drop for Package {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

/// `applications` in a manifest as packages have it.
fn manifest(applications: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
 xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
 xmlns:other="http://example.com/other" IgnorableNamespaces="uap10 other">
 <Identity Name="Some.App" Publisher="CN=Some" Version="1.0.0.0" />
 <Applications>{applications}</Applications>
</Package>"#
    )
}

/// One package may hold several apps, and two of them the same program.
#[test]
fn a_desktop_program_is_the_one_its_own_application_names_with_its_parameters() {
    let package = Package::holding(
        "desktop",
        &manifest(
            r#"<Application Id="App" Executable="app/Some.exe"
                EntryPoint="Windows.FullTrustApplication">
                <Extensions><other:Verb Id="Edit" Parameters="/p %1" /></Extensions>
               </Application>
               <Application Id="Other" Executable="app\Some.exe" uap10:Parameters="--other"
                EntryPoint="Windows.FullTrustApplication" uap10:TrustLevel="mediumIL" />"#,
        ),
    );
    let path = format!(r"{}\app\Some.exe", package.0.display());
    for (id, arguments) in [("App", ""), ("Other", "--other")] {
        let found = Program {
            path: path.clone(),
            arguments: arguments.to_owned(),
        };
        assert_eq!(package.app(id), Ok(found), "{id}");
    }
}

#[test]
fn a_store_app_is_refused_whatever_trust_level_it_has() {
    let package = Package::holding(
        "store",
        &manifest(
            r#"<Application Id="App" Executable="Some.exe" EntryPoint="Some.App" />
               <Application Id="Trusted" Executable="Some.exe" EntryPoint="Some.App"
                uap10:TrustLevel="mediumIL" uap10:RuntimeBehavior="windowsApp" />"#,
        ),
    );
    for id in ["App", "Trusted"] {
        let said = package.refused(id);
        assert!(said.contains(OTHER_POINT), "{id}: {said}");
    }
}

#[test]
fn a_program_outside_its_packages_folder_is_refused() {
    for file in [
        r"..\Some.exe",
        r"app\..\..\Some.exe",
        "app/../../Some.exe",
        r"C:\Windows\Some.exe",
        "C:Some.exe",
        r"\Windows\Some.exe",
        "/Windows/Some.exe",
        r"\\server\share\Some.exe",
        r"\\?\C:\Some.exe",
    ] {
        let application = format!(
            r#"<Application Id="App" Executable="{file}"
                EntryPoint="Windows.FullTrustApplication" />"#
        );
        let said = Package::holding("outside", &manifest(&application)).refused("App");
        assert!(said.contains("outside its own folder"), "{file}: {said}");
    }
}

#[test]
fn only_an_app_of_a_package_the_setting_names_is_started() {
    let paint = "Microsoft.Paint_11.2609.441.0_x64__8wekyb3d8bbwe";
    let setting = |names: &[&str]| -> Vec<String> { names.iter().map(|&n| n.into()).collect() };
    for names in [
        &["Microsoft.Paint"][..],
        &["Other", "Microsoft.Paint"],
        &["microsoft.paint"],
    ] {
        assert_eq!(named("Paint", paint, &setting(names)), Ok(()), "{names:?}");
    }
    for names in [&[][..], &["Microsoft"], &["Microsoft.Paint3D"], &["Paint"]] {
        let refused = named("Paint", paint, &setting(names)).expect_err("not named");
        assert_eq!(refused.code, ErrorCode::Refused);
        for part in [
            "`Paint` is an app of the package `Microsoft.Paint`,",
            "own_desktop.packaged_apps",
            "nothing was started",
        ] {
            assert!(refused.message.contains(part), "{part}: {refused}");
        }
    }
}

#[test]
fn what_a_manifest_does_not_say_plainly_is_refused() {
    let package = Package::holding(
        "unclear",
        &manifest(
            r#"<!-- <Application Id="Hidden" Executable="Some.exe"
                 EntryPoint="Windows.FullTrustApplication" /> -->
               <other:Application Id="Foreign" Executable="Some.exe"
                EntryPoint="Windows.FullTrustApplication" />
               <Application Id="NoPoint" Executable="Some.exe" uap10:TrustLevel="mediumIL" />
               <Application Id="NoProgram" EntryPoint="Windows.FullTrustApplication" />
               <Application Id="Script" Executable="Some.cmd"
                EntryPoint="Windows.FullTrustApplication" />
               <Application Id="Case" Executable="Some.exe"
                EntryPoint="windows.fullTrustApplication" />"#,
        ),
    );
    for (id, why) in [
        ("Hidden", "does not have it"),
        ("Foreign", "does not have it"),
        ("Absent", "does not have it"),
        ("nopoint", "does not have it"),
        ("NoPoint", "names no entry point"),
        ("NoProgram", "names no program"),
        ("Case", OTHER_POINT),
    ] {
        let said = package.refused(id);
        assert!(said.contains(why), "{id}: {said}");
    }
    let (code, said) = package.app("Script").unwrap_err();
    assert_eq!(code, ErrorCode::Unsupported);
    assert!(said.contains("names no program file"), "{said}");

    let broken = manifest(r#"<Application Id="App" Executable="Some.exe">"#);
    let broken = Package::holding("broken", &broken);
    assert!(broken.refused("Absent").contains("was not read ("));
    fs::remove_file(broken.0.join("AppxManifest.xml")).expect("it was there");
    assert!(broken.refused("App").contains("was not read ("));
}

/// Which of this machine's packaged apps `open` takes, with what it would
/// start. It reads the entries and their manifests and starts nothing.
#[test]
#[ignore = "reads the real Start menu, in English, and starts nothing"]
fn the_real_start_menus_packaged_apps_are_told_apart() {
    let found = on_shell_thread(Duration::from_secs(60), || {
        let apps = apps().expect("the Start menu lists its apps");
        let (by_name, by_file) = (
            chosen(&apps, "Paint", 10).expect("the Start menu has Paint"),
            chosen(&apps, "mspaint", 10).expect("its program is mspaint.exe"),
        );
        assert_eq!(by_file, by_name, "one entry, read the same");
        let setting = OwnDesktop::default().packaged_apps;
        let (mut found, mut opened) = (Vec::new(), Vec::new());
        for app in &apps {
            let entry = read(app).expect("the entry is read");
            if entry.package.is_some() {
                found.push((app.name.clone(), started(&app.name, entry.clone())));
                if opens(&app.name, entry, &setting).is_ok() {
                    opened.push(app.name.clone());
                }
            }
        }
        // By its program's file name it is held to the setting all the same.
        let (called, entry) = chosen(&apps, "notepad", 10).expect("Notepad is packaged");
        let refused = opens(&called, entry, &setting).expect_err("the setting has it not");
        Ok((found, opened, refused))
    });
    let (found, opened, refused) = found.expect("the Start menu answers");
    assert_eq!(opened, ["Paint"], "what the default setting lets start");
    println!("RAN: {refused}");
    assert!(refused.message.contains("Microsoft.WindowsNotepad"));
    for (name, starts) in &found {
        match starts {
            Ok(program) => println!("RAN: {name}: {} {}", program.path, program.arguments),
            Err(refused) => println!("RAN: {name}: {}", refused.message),
        }
    }
    let taken = found.iter().filter(|(_, starts)| starts.is_ok()).count();
    println!("RAN: {taken} of {} packaged apps", found.len());
    let starts = |name: &str| {
        let named = found.iter().find(|(called, _)| called == name);
        &named
            .unwrap_or_else(|| panic!("the Start menu has {name}"))
            .1
    };
    let paint = starts("Paint").as_ref().expect("a desktop program");
    assert!(paint.path.ends_with(r"\PaintApp\mspaint.exe"), "{paint:?}");
    let refused = starts("Calculator").as_ref().expect_err("a Store app");
    assert!(refused.message.contains(OTHER_POINT), "{refused}");
}
