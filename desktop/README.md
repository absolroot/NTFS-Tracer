# NTFS Tracer for Windows

## EN

Extract the x64 or x86 ZIP into a new folder and run **ntfs-desktop.exe**. The shared-runtime packages require the matching .NET 10 Runtime. Keep the image worker and CLI with the application. **Settings → Disk image** lists volumes and extracts the selected NTFS artifacts.

**Sources → Save investigation** stores local journal and MFT paths, SHA-256 digests, search settings, selected positions and the detail tab in a new `.ntfs-case` file. Open it again to verify and restore the investigation. Open a v1 .ntfs-tracer-case file to import its active view. Journal history uses the original byte offset. Transaction cases use the saved LSN when available. Use the leads filter to inspect matching records and follow them to file history or original bytes.

## KO

x64 또는 x86 ZIP을 새 폴더에 모두 풀고 **ntfs-desktop.exe**를 실행하세요. shared-runtime에는 같은 아키텍처의 .NET 10 런타임이 필요합니다. 이미지 추출 프로그램과 CLI도 같은 폴더에 두세요. **설정 → 디스크 이미지**에서 볼륨과 추출할 자료를 선택합니다.

**자료 → 조사 저장**은 로컬 변경 저널과 MFT 경로, SHA-256, 검색 조건, 선택 위치, 상세 탭을 새 `.ntfs-case` 파일에 저장합니다. 다시 열면 원본을 검증하고 조사를 복원합니다. 이전 조사 파일은 활성 화면을 불러옵니다. 파일 이력은 원본 위치로, 트랜잭션은 저장된 LSN이 있으면 해당 번호로 찾습니다. 조사 후보를 선택하면 해당 기록에서 파일 이력과 원본 바이트를 확인할 수 있습니다.

## JA

x64 または x86 の ZIP を新しいフォルダーに展開し、**ntfs-desktop.exe** を実行します。shared-runtime には同じアーキテクチャの .NET 10 Runtime が必要です。設定のディスクイメージ画面でボリュームと抽出対象を選びます。

調査を保存するとローカルのジャーナルや MFT のパス、SHA-256、検索条件、選択位置、詳細タブが `.ntfs-case` に記録されます。再開時に元ファイルを検証します。

Both editions support 16 interface languages. Some labels are machine translated. Untranslated diagnostics use English.

## Building from the repository root

Use Windows x64, Visual Studio C++ Build Tools and the Windows SDK, Rust stable (MSVC), .NET 10 SDK, PowerShell 7 and Python 3.11 or later. For a complete release, build the [native EWF library](../modules/EvidenceImage/Logical/Native/README.md) first. Build both DLLs. Install the i686-pc-windows-msvc Rust target and rust-docs component.

```powershell
./desktop/build.ps1 -Test
./desktop/package.ps1 -OutputDirectory artifacts/windows-release
```

For public builds, use a checkout, `CARGO_HOME` and `-TargetDir` outside the Windows user profile. Rust and native code can embed build paths in executables. The packaging command remaps compiler paths and checks every ZIP entry plus worker binaries before publication. It rejects packages containing local build paths.

The package command runs the desktop tests and packages the desktop application with its workers. Keep the worker files and notices in the same directory. The normal build excludes capture code. For the README, use Python 3.12 and Pillow 11.0.0. The language pages share English recordings from the synthetic fixtures.

```powershell
./tools/readme/update.ps1 -Check
./tools/readme/update.ps1
./tools/readme/update.ps1 -Only ntfs-search
```

The scenes, pointer positions, translated image descriptions and playback speed are stored in `tools/readme/gallery.json`. The full capture regenerates one overview and four detail clips. The generator stages and verifies assets before replacing them. It updates only marked media slots and the language links in the README.
