# NTFS Tracer for Windows

## EN

Extract the entire ZIP into a new folder. Run `ntfs-desktop.exe` on x64 or x86 for the interface in the GIFs. Choose **Settings → Disk image**, read the volumes, select the artifacts and an extraction folder, then extract. Open the journal and MFT in the main view or open the extracted `$LogFile` from Settings. `NtfsTracer.exe` opens Classic. The `shared-runtime` download needs the matching .NET 10 Desktop Runtime.

Choose the language by its native name in Settings. Some new labels use machine translations. Untranslated diagnostics fall back to English.

| Capability | GPUI | Classic |
| --- | --- | --- |
| Windows | x64, x86 | x64, x86 |
| Interface languages | 16 languages | 16 languages |
| $J + $MFT | Yes | Yes |
| File history / Hex / JSON | Yes | Yes |
| CSV / $LogFile / Tracker | Yes | Yes |
| Disk image intake | Yes | Yes |

Settings → **Open Classic** starts a separate window. In the File menu, **Reopen sources in Classic** passes the loaded files by path. The files are read again. Check their hashes before comparing results. Image extracts, filters, bookmarks and selection state are not transferred. For an image, open it again in Classic.

## KO

Windows x64와 x86 모두 ZIP을 새 폴더에 풀고 `ntfs-desktop.exe`를 실행하면 GIF에 나온 화면이 열립니다. **설정 → 디스크 이미지 → 볼륨 확인**에서 추출할 자료와 저장 폴더를 고르세요. 변경 저널과 `$MFT`는 기본 조사 화면에서, 추출한 `$LogFile`은 설정의 로그 분석에서 열 수 있습니다. `NtfsTracer.exe`는 기존 앱입니다. `shared-runtime`에는 같은 아키텍처의 .NET 10 데스크톱 런타임이 필요합니다.

설정에서 언어 이름을 눌러 16개 언어 중 하나를 선택할 수 있습니다. 일부 새 문구에는 기계 번역을 적용했으며 번역되지 않은 진단 메시지는 영어로 표시됩니다.

설정에서 **기존 앱 열기**를 누르면 별도 창이 열립니다. 파일 메뉴의 **기존 앱에서 원본 다시 열기**는 분석을 마친 파일 경로만 전달합니다. 원본을 새로 읽으므로 결과를 대조하기 전에 해시를 확인하세요. 디스크 이미지에서 추출한 파일, 필터, 북마크와 선택 위치는 전달하지 않습니다. 이미지는 기존 앱에서 다시 선택하세요.

## JA

Windows x64 と x86 のどちらでも ZIP を新しいフォルダーに展開し、`ntfs-desktop.exe` を起動します。設定からディスクイメージを開き、ボリューム、抽出対象、保存先を選択します。抽出した `$LogFile` は設定のログ解析から開きます。従来版は `NtfsTracer.exe` です。`shared-runtime` には同じアーキテクチャの .NET 10 Desktop Runtime が必要です。

設定の言語名を選択すると、16 言語から表示言語を切り替えられます。新しい項目の一部は機械翻訳です。未翻訳の診断メッセージは英語で表示されます。

設定の **Open Classic** で別のウィンドウを開きます。ファイルメニューの **Reopen sources in Classic** は読み込んだファイルのパスを渡します。再読込後にハッシュを確認してください。ディスクイメージからの抽出ファイル、フィルター、ブックマーク、選択位置は引き継ぎません。イメージは Classic で再選択してください。

## Building from the repository root

Use Windows x64, Visual Studio C++ Build Tools and the Windows SDK, Rust stable (MSVC), .NET 10 SDK, PowerShell 7 and Python 3.11 or later. For a complete release, build the [native EWF library](../modules/EvidenceImage/Logical/Native/README.md) first. Build both DLLs. Install the i686-pc-windows-msvc Rust target and rust-docs component.

```powershell
./desktop/build.ps1 -Test
./desktop/package.ps1 -OutputDirectory artifacts/windows-release
```

For public builds, use a checkout, `CARGO_HOME` and `-TargetDir` outside the Windows user profile. Rust and native code can embed build paths in executables. The packaging command remaps compiler paths and checks every ZIP entry plus worker binaries before publication. It rejects packages containing local build paths.

The package command runs the desktop tests and combines the Classic packages and new executable. Keep the worker files and notices in the same directory. The normal build excludes capture code. For the README, use Python 3.12 and Pillow 11.0.0. The language pages share English recordings from the synthetic fixtures.

```powershell
./tools/readme/update.ps1 -Check
./tools/readme/update.ps1
./tools/readme/update.ps1 -Only ntfs-search
```

The scenes, pointer positions, translated image descriptions and playback speed are stored in `tools/readme/gallery.json`. The full capture regenerates one overview and four detail clips. The generator stages and verifies assets before replacing them. It updates only marked media slots and the language links in the README.
