# Sends a new version to everybody who has Smooth. See "Making a release" in CONTRIBUTING.md.
#   tools\release.ps1 build     GitHub builds the version in Cargo.toml. Nobody is offered it yet
#   tools\release.ps1 check     fetches that file and looks at it
#   tools\release.ps1 publish   offers the very same file to everybody
param([Parameter(Mandatory)][ValidateSet('build', 'check', 'publish')][string]$Step)
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
$repo = 'karimdc5/smooth'

function Get-Api($path) {
    try { Invoke-RestMethod "https://api.github.com/repos/$repo/$path" -Headers @{ 'User-Agent' = 'smooth-release' } }
    catch { if ($_.Exception.Response.StatusCode.value__ -eq 404) { $null } else { throw } }
}
function Wait-For($what, $minutes, [scriptblock]$there) {
    $end = (Get-Date).AddMinutes($minutes)
    while ((Get-Date) -lt $end) {
        $r = & $there
        if ($r) { return $r }
        Start-Sleep 30
    }
    throw "$what did not appear within $minutes minutes. Look at https://github.com/$repo/actions"
}
function Send-Tag($tag) {
    git tag $tag; if ($LASTEXITCODE) { throw "The tag $tag is there already" }
    git push origin "refs/tags/$tag"; if ($LASTEXITCODE) { git tag -d $tag; throw 'GitHub did not take the tag' }
}

$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
if (-not $version) { throw 'No version in Cargo.toml' }
$tag = "v$version"

switch ($Step) {
    'build' {
        git fetch -q origin main; if ($LASTEXITCODE) { throw 'GitHub does not answer' }
        if (git status --porcelain) { throw 'There are changes that are not committed' }
        if ((git rev-parse HEAD) -ne (git rev-parse origin/main)) { throw 'This is not what is on GitHub as main' }
        if (-not (Select-String -Path CHANGELOG.md -SimpleMatch "## $version" -Quiet)) { throw "CHANGELOG.md says nothing about $version" }
        $before = Get-Api 'releases/latest'
        if ($before -and [version]$version -le [version]$before.tag_name.TrimStart('v')) { throw "$version is not newer than $($before.tag_name)" }
        Send-Tag $tag
        $r = Wait-For "Smooth $version" 20 { Get-Api "releases/tags/$tag" }
        "Built, and offered to nobody yet: $($r.html_url)"
    }
    'check' {
        $r = Get-Api "releases/tags/$tag"; if (-not $r) { throw "$tag has not been built" }
        $file = $r.assets | Where-Object name -eq 'smooth.exe'
        $dir = Join-Path $env:TEMP "smooth-$version-$(Get-Random)"
        New-Item -ItemType Directory $dir | Out-Null
        $exe = "$dir\smooth.exe"
        Invoke-WebRequest $file.browser_download_url -OutFile $exe -UseBasicParsing
        $sum = 'sha256:' + (Get-FileHash $exe -Algorithm SHA256).Hash.ToLower()
        if ($sum -ne $file.digest) { throw 'What arrived is not what was published' }
        # Nothing about whoever makes the release. The name of the repository may well contain their name.
        $bytes = [IO.File]::ReadAllBytes($exe)
        $text = [Text.Encoding]::GetEncoding(28591).GetString($bytes)
        $wide = [Text.Encoding]::Unicode.GetString($bytes) + [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1)
        $all = ($text + $wide).Replace($repo, '')
        # Commits that are only on this computer may have been made under another name.
        $mine = @($env:USERNAME, $env:COMPUTERNAME) + @(git log --branches --not --remotes --format='%an%n%ae') + @(git config --global user.name; git config --global user.email)
        $mine = $mine | Where-Object { $_ -and $_.Length -gt 3 } | Sort-Object -Unique
        $bad = @($mine | Where-Object { $all -match "(?<![A-Za-z])$([regex]::Escape($_))(?![A-Za-z])" } | ForEach-Object { "a name or address of yours: $_" })
        foreach ($p in '[A-Za-z]:\\Users\\(?!runneradmin|Public|Default|\\|\W)\w+', 'gh[pousr]_[A-Za-z0-9]{30,}', 'github_pat_\w{20,}', '(?<![A-Za-z])sk-[A-Za-z0-9_-]{30,}', '-----BEGIN [A-Z ]*PRIVATE KEY') {
            if ($all -match $p) { $bad += "something like: $($Matches[0])" }
        }
        if ($bad) { throw "This must not go out. In it is $($bad -join ', ')" }
        $said = (& $exe --version | Out-String).Trim()
        if ($said -ne "Smooth $version") { throw "It does not start, or says something else: $said" }
        "Fine: $said, $([math]::Round($file.size / 1MB, 1)) MB, $sum"
        "The file is $exe. Try it with --try, and update an older copy to it, before you publish."
    }
    'publish' {
        $r = Get-Api "releases/tags/$tag"; if (-not $r) { throw "$tag has not been built" }
        Send-Tag "publish-$tag"
        $null = Wait-For "Smooth $version as the newest one" 10 { $l = Get-Api 'releases/latest'; $l -and $l.tag_name -eq $tag }
        "Out: $($r.html_url)"
    }
}
