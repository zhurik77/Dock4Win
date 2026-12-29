"""Local-only package contracts and a shortcut migration fixture using Tauri's NSIS helpers."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
TAURI = ROOT / "apps/settings/src-tauri"
NSI = (TAURI / "installer/installer.nsi").read_text(encoding="utf-8")
BUNDLE = json.loads((TAURI / "tauri.bundle.conf.json").read_text(encoding="utf-8"))


class Installer(unittest.TestCase):
    def test_plugin_schema_uses_the_installed_product_name(self):
        app = json.loads((TAURI / "tauri.conf.json").read_text(encoding="utf-8"))
        schema = json.loads((ROOT / "scripts/plugins/plugin.schema.json").read_text(encoding="utf-8"))
        self.assertTrue(schema["title"].startswith(app["productName"] + " "))

    def test_recovery_messages_keep_the_public_product_name(self):
        for module in ("guard.rs", "recovery.rs"):
            source = (ROOT / "apps/dock/src" / module).read_text(encoding="utf-8")
            with self.subTest(module=module):
                # The named IPC events still use the original identifier.
                self.assertNotRegex(source, r'"[^"\n]*\bMuelle\b(?!\.)[^"\n]*"')

    def test_release_builder_uses_locked_dependencies_and_publishes_checksums(self):
        build = (ROOT / "scripts/build-installer.ps1").read_text(encoding="utf-8")
        for token in ("--frozen-lockfile", "build --locked --release", "third_party_notices.py",
                      "Dock4Win_", "SHA256SUMS.txt", "Get-FileHash"):
            self.assertIn(token, build)
        self.assertNotIn("TAURI_SIGNING_PRIVATE_KEY", build)

    def test_localized_menu_labels_match_the_installer(self):
        for folder in ("apps/dock/src/strings", "crates/muelle-search/src/strings"):
            files = list((ROOT / folder).glob("*.rs"))
            self.assertGreaterEqual(len(files), 11)
            for path in files:
                with self.subTest(path=path):
                    self.assertIn("Dock4Win", path.read_text(encoding="utf-8"))

    def test_interactive_first_launch_offers_privacy_and_preserves_autostart(self):
        hooks = (TAURI / "installer/hooks.nsh").read_text(encoding="utf-8")
        post = hooks.split("!macro NSIS_HOOK_POSTINSTALL", 1)[1].split("!macroend", 1)[0]
        self.assertIn("$MuelleFirstInstall = 1", post.split("--autostart on")[0])
        page = (TAURI / "installer/privacy-page.nsh").read_text(encoding="utf-8")
        guard = page.split("Function MuellePrivacyPage", 1)[1].split("nsDialogs::Create")[0]
        self.assertIn("IfSilent", guard)
        self.assertIn("$UpdateMode = 1", guard)
        self.assertIn("$MuelleFirstInstall <> 1", guard)
        self.assertNotIn("$PassiveMode = 1", guard)
        self.assertIn("https://github.com/zhurik77/Dock4Win#privacy", page)

    def test_identity_survives_the_rebrand(self):
        app = json.loads((TAURI / "tauri.conf.json").read_text(encoding="utf-8"))
        self.assertEqual(app["productName"], "Dock4Win")
        self.assertEqual(app["identifier"], "app.muelle.settings")
        self.assertIn("Dock4Win", app["app"]["windows"][0]["title"])
        self.assertEqual(BUNDLE["bundle"]["publisher"], "MacUniverse IT")
        self.assertFalse(BUNDLE["bundle"]["createUpdaterArtifacts"])
        self.assertEqual(BUNDLE["bundle"]["windows"]["nsis"]["installMode"], "currentUser")
        for value in [
            '!define DISPLAYNAME "Dock4Win"',
            'Name "${DISPLAYNAME}"',
            'BrandingText "Powered by MacUniverse IT"',
            'VIAddVersionKey "ProductName" "${PRODUCTNAME}"',
            r'Uninstall\Muelle"',
            r'StrCpy $INSTDIR "$LOCALAPPDATA\Programs\${PRODUCTNAME}"',
            'WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "${DISPLAYNAME}"',
        ]:
            self.assertIn(value, NSI)
        for file in ("apps/dock/build.rs", "crates/muelle-hook/build.rs"):
            code = (ROOT / file).read_text(encoding="utf-8")
            self.assertIn('"ProductName", "Dock4Win"', code)
            self.assertIn("Dock4Win", code)
            self.assertIn("Powered by MacUniverse IT", code)
            self.assertIn("Copyright (c) 2026 MacUniverse IT", code)

    def test_licenses_are_packaged_before_compilation(self):
        resources = BUNDLE["bundle"]["resources"]
        self.assertEqual(resources["../../../NOTICE"], "NOTICE")
        license_text = (ROOT / "LICENSE").read_text(encoding="utf-8")
        self.assertIn("Copyright (c) 2026 MacUniverse IT", license_text)
        self.assertNotIn("Muelle", license_text)
        notice = (ROOT / "NOTICE").read_text(encoding="utf-8")
        self.assertIn("Copyright (c) 2026 Muelle contributors", notice)
        self.assertIn("Permission is hereby granted", notice)
        self.assertIn("THE SOFTWARE IS PROVIDED", notice)
        self.assertEqual(resources["../../../LICENSE"], "LICENSE")
        self.assertEqual(resources["binaries/THIRD-PARTY-NOTICES.txt"], "THIRD-PARTY-NOTICES.txt")
        self.assertIn("third_party_notices.py", BUNDLE["build"]["beforeBuildCommand"])
        self.assertTrue((ROOT / "scripts/third_party_notices.py").is_file())
        self.assertIn("Permission is hereby granted", (ROOT / "LICENSE").read_text(encoding="utf-8"))

    def test_notices_include_the_locked_dependencies_and_no_local_paths(self):
        sys.path.insert(0, str(ROOT / "scripts"))
        try:
            import third_party_notices as notices
            text = notices.report(offline=True)
        finally:
            sys.path.pop(0)
        for token in ("react-dom ", "scheduler ", "@tauri-apps/api ", "tauri ",
                      "webview2-com ", "selectors ", "MPL-2.0", "CC BY 4.0",
                      "MET Norway", "Open-Meteo", "BigDataCloud", "GeoNames",
                      "Permission is hereby granted", "Mozilla Public License"):
            self.assertIn(token, text)
        self.assertNotIn(str(Path.home()), text)
        self.assertNotIn(str(ROOT), text)
        self.assertNotIn("@vitejs/plugin-react", text)
        self.assertIn("Copyright (c) 2021 Bill Avery", text)
        self.assertIn("/Microsoft.Web.WebView2/1.0.3800.47/License", text)
        self.assertIn("Copyright (c) 2011 The ANTLR Project", text)

    def test_sdk_documents_match_the_official_nuget_files(self):
        sys.path.insert(0, str(ROOT / "scripts"))
        try:
            import third_party_notices as notices
        finally:
            sys.path.pop(0)
        # SHA-256 after normalizing whitespace in the package's LICENSE.txt and NOTICE.txt.
        for document, digest in [
            (notices.SDK_LICENSE, "009bc47dc0881d95f92e240040400d3d32c4b291e3097dc4063c8c3df1efe279"),
            (notices.SDK_NOTICE, "9f6502541de84a8ef06f4d29e0e6cc1c89d2d62d1801714a274ba4683f05ab52"),
        ]:
            self.assertEqual(hashlib.sha256(" ".join(document.split()).encode()).hexdigest(), digest)
        with tempfile.TemporaryDirectory(prefix="dock4win-sdk-") as directory:
            loader = Path(directory) / "WebView2LoaderStatic.lib"
            loader.write_bytes(b"fixture")
            with self.assertRaisesRegex(RuntimeError, "WebView2"):
                notices.webview2_documents(loader)

    @unittest.skipUnless(sys.platform == "win32", "NSIS fixture runs only on Windows")
    def test_shortcut_migration(self):
        compiler = Path(os.environ["LOCALAPPDATA"]) / "tauri/NSIS/makensis.exe"
        utils = ROOT / "target/release/nsis/x64/utils.nsh"
        if not compiler.is_file() or not utils.is_file():
            self.skipTest("build an NSIS package once for the cached tools")
        macros = NSI[NSI.index("!macro Dock4WinMigrateOne"):NSI.index("Function CreateOrUpdateStartMenuShortcut")]
        with tempfile.TemporaryDirectory(prefix="dock4win-links-") as directory:
            work = Path(directory).resolve()
            shutil.copyfile(utils, work / "utils.nsh")
            script = r'''
Unicode true
RequestExecutionLevel user
SilentInstall silent
Name "Dock4Win shortcut fixture"
OutFile "fixture.exe"
!include MUI2.nsh
!include Win\COM.nsh
!include Win\Propkey.nsh
!include "utils.nsh"
!define PRODUCTNAME "Dock4Win"
!define DISPLAYNAME "Dock4Win"
!define MAINBINARYNAME "fixture"
!define BUNDLEID "app.muelle.fixture"
Var OldMainBinaryName
Var WixMode
Var UpdateMode
Var NoShortcutMode
__MACROS__
Function TryCreate
  StrCpy $R0 0
  !insertmacro Dock4WinMigrateLink "$EXEDIR\$8"
  !insertmacro Dock4WinCreateLink "$EXEDIR\$8"
FunctionEnd
Section
  GetFullPathName $INSTDIR "$EXEDIR"
  StrCpy $OldMainBinaryName ""
  CreateDirectory "$EXEDIR\prior"
  CreateShortcut "$EXEDIR\prior\DockTempo.lnk" "$INSTDIR\fixture.exe"
  !insertmacro Dock4WinMigrateLink "$EXEDIR\prior"
  CreateDirectory "$EXEDIR\owned"
  CreateDirectory "$EXEDIR\foreign"
  CreateDirectory "$EXEDIR\occupied"
  CreateDirectory "$EXEDIR\empty"
  CreateShortcut "$EXEDIR\owned\Muelle.lnk" "$INSTDIR\fixture.exe"
  CreateShortcut "$EXEDIR\foreign\Muelle.lnk" "$INSTDIR\utils.nsh"
  CreateShortcut "$EXEDIR\occupied\Muelle.lnk" "$INSTDIR\fixture.exe"
  CreateShortcut "$EXEDIR\occupied\Dock4Win.lnk" "$INSTDIR\utils.nsh"
  !insertmacro Dock4WinMigrateLink "$EXEDIR\owned"
  !insertmacro Dock4WinMigrateLink "$EXEDIR\owned"
  !insertmacro Dock4WinMigrateLink "$EXEDIR\foreign"
  !insertmacro Dock4WinMigrateLink "$EXEDIR\occupied"
  !insertmacro Dock4WinMigrateLink "$EXEDIR\empty"
  StrCpy $WixMode 0
  StrCpy $UpdateMode 0
  StrCpy $NoShortcutMode 0
  StrCpy $8 "fresh"
  Call TryCreate
  Call TryCreate
  StrCpy $8 "occupied"
  Call TryCreate
  StrCpy $8 "update"
  StrCpy $UpdateMode 1
  Call TryCreate
  StrCpy $8 "disabled"
  StrCpy $UpdateMode 0
  StrCpy $NoShortcutMode 1
  Call TryCreate
  !insertmacro IsShortcutTarget "$EXEDIR\occupied\Dock4Win.lnk" "$INSTDIR\utils.nsh"
  Pop $0
  ${If} $0 != 1
    SetErrorLevel 1
  ${EndIf}
SectionEnd
'''
            source = work / "fixture.nsi"
            source.write_text(script.replace("__MACROS__", macros), encoding="utf-8")
            subprocess.run([compiler, "/V1", source], cwd=work, check=True, timeout=30)
            subprocess.run([work / "fixture.exe"], cwd=work, check=True,
                           creationflags=subprocess.CREATE_NO_WINDOW, timeout=20)
            names = lambda d: sorted(f.name for f in (work / d).glob("*.lnk"))
            self.assertEqual(names("prior"), ["Dock4Win.lnk"])
            self.assertEqual(names("owned"), ["Dock4Win.lnk"])
            self.assertEqual(names("foreign"), ["Muelle.lnk"])
            self.assertEqual(names("occupied"), ["Dock4Win.lnk", "Muelle.lnk"])
            self.assertEqual(names("empty"), [])
            self.assertEqual(names("fresh"), ["Dock4Win.lnk"])
            self.assertEqual(names("disabled"), [])
            self.assertEqual(names("update"), [])


if __name__ == "__main__":
    unittest.main()
