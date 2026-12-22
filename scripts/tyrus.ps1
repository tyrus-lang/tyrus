param(
    [switch]$AlgorithmsOnly,
    [switch]$CodegenOnly,
    [string]$TestTarget,
    [string]$TestFilter
)

if ($AlgorithmsOnly -and $TestTarget) { throw 'Choose either -AlgorithmsOnly or -TestTarget.' }
if ($CodegenOnly -and ($AlgorithmsOnly -or $TestTarget -or $TestFilter)) { throw 'Choose -CodegenOnly without other test selectors.' }
if ($TestFilter -and -not $TestTarget) { throw '-TestFilter requires -TestTarget.' }

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (Get-Variable -Name PSNativeCommandUseErrorActionPreference -ErrorAction SilentlyContinue) {
    $PSNativeCommandUseErrorActionPreference = $false
}

$projectDir = Split-Path -Parent (Split-Path -Parent $PSCommandPath)
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$installDir = if ($env:TYRUS_INSTALL_DIR) { $env:TYRUS_INSTALL_DIR } else { Join-Path $cargoHome 'bin' }
$runtimeDir = if ($env:TYRUS_RUNTIME_DIR) { $env:TYRUS_RUNTIME_DIR } else { Join-Path $cargoHome 'lib/tyrus' }
$systemRuntimeTargetDir = Join-Path $projectDir 'target/tyrus-system-runtime'
$nativeLibsManifest = Join-Path $projectDir 'target/release/tyrus-native-libs.json'

# The distributed Windows LLVM libraries use the static MSVC runtime. Match the
# release workflow so LLVM, Rust, and native dependencies use the same CRT.
if ($env:OS -eq 'Windows_NT' -and $env:RUSTFLAGS -notlike '*+crt-static*') {
    $env:RUSTFLAGS = "$($env:RUSTFLAGS) -C target-feature=+crt-static".Trim()
}

if ($env:OS -eq 'Windows_NT') {
    if (-not $env:VCToolsInstallDir) {
        $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
        if (-not (Test-Path -LiteralPath $vswhere)) {
            throw 'Visual Studio Installer was not found; install Visual Studio Build Tools with the C++ workload.'
        }
        $vsInstallation = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($LASTEXITCODE -ne 0 -or -not $vsInstallation) {
            throw 'Visual Studio Build Tools with the C++ workload were not found.'
        }
        $toolsets = Join-Path $vsInstallation 'VC/Tools/MSVC'
        $toolset = Get-ChildItem -LiteralPath $toolsets -Directory | Where-Object {
            Test-Path -LiteralPath (Join-Path $_.FullName 'lib/x64/libcmt.lib')
        } | Sort-Object Name -Descending | Select-Object -First 1
        if (-not $toolset) { throw 'The x64 MSVC libraries were not found.' }
        $env:VCToolsInstallDir = $toolset.FullName
    }

    $sdkRoot = if ($env:WindowsSdkDir) { $env:WindowsSdkDir } else { Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10' }
    $sdkLibraries = Join-Path $sdkRoot 'Lib'
    $sdkVersion = if ($env:WindowsSDKLibVersion) { $env:WindowsSDKLibVersion } else { $env:WindowsSDKVersion }
    if (-not $sdkVersion) {
        $sdk = Get-ChildItem -LiteralPath $sdkLibraries -Directory | Where-Object {
            (Test-Path -LiteralPath (Join-Path $_.FullName 'ucrt/x64/libucrt.lib')) -and
            (Test-Path -LiteralPath (Join-Path $_.FullName 'um/x64/psapi.lib'))
        } | Sort-Object Name -Descending | Select-Object -First 1
        if (-not $sdk) { throw 'The x64 Windows SDK libraries were not found.' }
        $sdkVersion = $sdk.Name
    }
    $msvcLib = Join-Path $env:VCToolsInstallDir 'lib/x64'
    $ucrtLib = Join-Path (Join-Path $sdkLibraries $sdkVersion) 'ucrt/x64'
    $umLib = Join-Path (Join-Path $sdkLibraries $sdkVersion) 'um/x64'
    foreach ($library in @((Join-Path $msvcLib 'libcmt.lib'), (Join-Path $ucrtLib 'libucrt.lib'), (Join-Path $umLib 'psapi.lib'))) {
        if (-not (Test-Path -LiteralPath $library)) { throw "Required MSVC library was not found: $library" }
    }
    $env:WindowsSdkDir = $sdkRoot
    $env:WindowsSDKLibVersion = $sdkVersion
    $env:LIB = (@($msvcLib, $ucrtLib, $umLib, $env:LIB) | Where-Object { $_ }) -join ';'
}

function Invoke-CheckedCommand {
    param(
        [Parameter(Mandatory = $true)][string]$Command,
        [Parameter(Mandatory = $true)][string[]]$CommandArguments
    )
    & $Command @CommandArguments
    if ($LASTEXITCODE -ne 0) {
        throw "Command failed with exit code ${LASTEXITCODE}: $Command $($CommandArguments -join ' ')"
    }
}

function Copy-Atomically {
    param(
        [Parameter(Mandatory = $true)][string]$Source,
        [Parameter(Mandatory = $true)][string]$Destination
    )
    $destinationDirectory = Split-Path -Parent $Destination
    New-Item -ItemType Directory -Force -Path $destinationDirectory | Out-Null
    $temporary = Join-Path $destinationDirectory ".tyrus-$([guid]::NewGuid().ToString('N')).tmp"
    try {
        Copy-Item -LiteralPath $Source -Destination $temporary
        Move-Item -LiteralPath $temporary -Destination $Destination -Force
    } finally {
        Remove-Item -LiteralPath $temporary -Force -ErrorAction SilentlyContinue
    }
}

function Write-NativeLinkManifest {
    param([switch]$Release)
    $profile = if ($Release) { 'release' } else { 'debug' }
    $manifest = Join-Path $projectDir "target/$profile/tyrus-native-libs.json"
    $nativeOutput = Join-Path $env:TEMP "tyrus-native-libs-$([guid]::NewGuid().ToString('N')).txt"
    $cargoArguments = @('--color', 'never', 'rustc')
    if ($Release) { $cargoArguments += '--release' }
    $cargoArguments += @('--package', 'tyrus-runtime', '--lib', '--', '--print=native-static-libs')
    try {
        $previousErrorActionPreference = $ErrorActionPreference
        try {
            # Windows PowerShell 5.1 turns native stderr into NativeCommandError records.
            # Cargo writes normal build progress to stderr, so do not let those records
            # abort this command before its exit code and captured output are checked.
            $ErrorActionPreference = 'Continue'
            & cargo @cargoArguments *> $nativeOutput
            $nativeStatus = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $previousErrorActionPreference
        }
        Get-Content -LiteralPath $nativeOutput | ForEach-Object { Write-Host $_ }
        if ($nativeStatus -ne 0) {
            throw "Could not collect $profile native linker arguments from tyrus-runtime."
        }
        $rustcVersionOutput = & rustc -vV
        if ($LASTEXITCODE -ne 0) { throw 'Could not inspect the active Rust toolchain.' }
        $hostLine = ($rustcVersionOutput | Select-String '^host: ' | Select-Object -First 1).Line
        if (-not $hostLine) { throw 'Could not determine the active Rust target triple.' }
        $nativeTarget = ($hostLine -split '\s+', 2)[1]
        Invoke-CheckedCommand python @('scripts/ci/extract_native_static_libs.py', $nativeOutput, $manifest, '--target', $nativeTarget)
        Invoke-CheckedCommand python @('scripts/ci/copy_windows_native_libraries.py', $manifest, (Join-Path $projectDir "target/$profile"), '--cargo-home', $cargoHome)
    } finally {
        Remove-Item -LiteralPath $nativeOutput -Force -ErrorAction SilentlyContinue
    }
}

Push-Location $projectDir
try {
    if (-not $CodegenOnly) {
        Write-Host '==> Building the runtime static library for tests'
        Invoke-CheckedCommand cargo @('build', '--package', 'tyrus-runtime')
        Write-Host '==> Collecting debug runtime linker arguments for tests'
        Write-NativeLinkManifest
    }

    $testArguments = if ($CodegenOnly) {
        @('test', '--no-fail-fast', '--package', 'tyrus-codegen', '--lib', '--', '--test-threads=1')
    } elseif ($TestTarget) {
        $selectedArguments = @('test', '--no-fail-fast', '--package', 'tyrus', '--test', $TestTarget, '--')
        if ($TestFilter) { $selectedArguments += @($TestFilter, '--exact') }
        $selectedArguments + @('--test-threads=1')
    } elseif ($AlgorithmsOnly) {
        @('test', '--no-fail-fast', '--package', 'tyrus', '--test', 'algorithm_runtime', '--', '--test-threads=1')
    } else {
        @('test', '--no-fail-fast', '--workspace', '--', '--test-threads=1')
    }
    Write-Host "==> Running cargo $($testArguments -join ' ')"
    $testLogDirectory = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $env:TEMP }
    $testLog = Join-Path $testLogDirectory 'tyrus-cargo-test-workspace.log'
    $previousErrorActionPreference = $ErrorActionPreference
    try {
        # Windows PowerShell 5.1 reports native stderr lines as errors even when
        # Cargo is only printing normal compilation progress.
        $ErrorActionPreference = 'Continue'
        & cargo @testArguments 2>&1 | Tee-Object -FilePath $testLog | ForEach-Object {
            Write-Host ([string]$_) -ForegroundColor Gray
        }
        $testStatus = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previousErrorActionPreference
    }
    $testOutput = Get-Content -LiteralPath $testLog
    $failureOutput = [System.Collections.Generic.List[string]]::new()
    $collectFailure = $false
    foreach ($line in $testOutput) {
        if ($line -match '^---- .+ (stdout|stderr) ----$') { $collectFailure = $true }
        if ($collectFailure) { $failureOutput.Add($line) }
        if ($collectFailure -and $line -match '^test result: FAILED') { $collectFailure = $false }
        if ($line -match '^error: (test failed|could not compile)') { $failureOutput.Add($line) }
    }
    $targetDir = Join-Path $projectDir 'target'
    New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
    $errorsFile = Join-Path $targetDir 'errors.txt'
    if ($failureOutput.Count -gt 0) {
        Set-Content -LiteralPath $errorsFile -Value $failureOutput
    } else {
        Set-Content -LiteralPath $errorsFile -Value 'No test failures.'
    }
    $testResults = [regex]::Matches(($testOutput -join "`n"), 'test result:.*?([0-9]+) passed; ([0-9]+) failed')
    $testsPassed = 0
    $testsFailed = 0
    foreach ($testResult in $testResults) {
        $testsPassed += [int]$testResult.Groups[1].Value
        $testsFailed += [int]$testResult.Groups[2].Value
    }
    Write-Host "==> Test summary: $testsPassed passed, $testsFailed failed"
    Write-Host "==> Failures written to target/errors.txt"
    if ($testStatus -ne 0) {
        throw "Workspace tests failed with exit code $testStatus."
    }
    if ($AlgorithmsOnly -or $CodegenOnly -or $TestTarget) {
        Write-Host '==> Selected tests passed; diagnostic run complete.'
        return
    }

    Write-Host '==> Building the compiler and runtime in release mode'
    Invoke-CheckedCommand cargo @('build', '--release', '--package', 'tyrus', '--package', 'tyrus-runtime')

    Write-Host '==> Collecting Windows runtime linker arguments'
    Write-NativeLinkManifest -Release

    Write-Host '==> Building the system-allocator runtime for sanitizer examples'
    $previousTargetDir = $env:CARGO_TARGET_DIR
    try {
        $env:CARGO_TARGET_DIR = $systemRuntimeTargetDir
        Invoke-CheckedCommand cargo @('build', '--release', '--package', 'tyrus-runtime', '--features', 'system-allocator')
    } finally {
        $env:CARGO_TARGET_DIR = $previousTargetDir
    }

    Write-Host "==> Installing tyrus into $installDir"
    Copy-Atomically (Join-Path $projectDir 'target/release/tyrus.exe') (Join-Path $installDir 'tyrus.exe')

    Write-Host "==> Installing the runtime into $runtimeDir"
    Copy-Atomically (Join-Path $projectDir 'target/release/tyrus_runtime.lib') (Join-Path $runtimeDir 'tyrus_runtime.lib')
    Copy-Atomically $nativeLibsManifest (Join-Path $runtimeDir 'tyrus-native-libs.json')
    foreach ($library in Get-ChildItem -LiteralPath (Join-Path $projectDir 'target/release') -Filter 'windows.*.lib' -File) {
        Copy-Atomically $library.FullName (Join-Path $runtimeDir $library.Name)
    }
    Copy-Atomically (Join-Path $systemRuntimeTargetDir 'release/tyrus_runtime.lib') (Join-Path $runtimeDir 'tyrus_runtime_system.lib')

    Write-Host '==> tyrus updated successfully'
    & (Join-Path $installDir 'tyrus.exe') --version
    if ($LASTEXITCODE -ne 0) { throw 'The installed Tyrus executable failed to start.' }
    Write-Host '    Reload the editor to restart any running Language Server.'
} finally {
    Pop-Location
}
