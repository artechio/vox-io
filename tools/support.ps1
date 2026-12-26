<#
Copies the goal and the supporters from Reymit into support.json on GitHub, which the start page of the app shows.
For the owner's own computer. The keys of the overlays can do more than read, so they stay here, encrypted for this
Windows user, and never go into the app or the repository.

  powershell -ExecutionPolicy Bypass -File support.ps1            asks once for links and token, then runs every 3 hours
  powershell -ExecutionPolicy Bypass -File support.ps1 -Remove    takes everything away again

Keep this file plain ASCII: Windows PowerShell 5.1 misreads anything else.
#>
param([switch]$Run, [switch]$Remove, [string]$Site = 'https://reymit.ir', [string]$Api = 'https://api.github.com')
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$name = 'VoxIO supporters'
$dir = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'VoxIO-support'
$file = 'repos/artechio/vox-io/contents/support.json'

function Lock([string]$s) { ConvertTo-SecureString $s -AsPlainText -Force | ConvertFrom-SecureString }
function Unlock([string]$s) { (New-Object Net.NetworkCredential('', (ConvertTo-SecureString $s))).Password }

function Web([string]$url, [string]$token, [string]$put) {
    $w = New-Object Net.WebClient; $w.Encoding = New-Object Text.UTF8Encoding($false); $w.Headers['User-Agent'] = 'vox-io'
    if ($token) { $w.Headers['Authorization'] = "Bearer $token"; $w.Headers['Accept'] = 'application/vnd.github+json' }
    try { if ($put) { $w.UploadString($url, 'PUT', $put) } else { $w.DownloadString($url) } }
    catch {
        # The address holds a key, so it is never part of a message.
        $e = $_.Exception; while ($e.InnerException -and -not ($e -is [Net.WebException])) { $e = $e.InnerException }
        $code = if ($e -is [Net.WebException] -and $e.Response) { [int]$e.Response.StatusCode } else { 0 }
        $text = "$(([Uri]$url).Host): " + $(if ($code) { "answer $code" } else { 'no connection' })
        if ($token -and $code -eq 401) { $text += ' - the token is wrong or too old' }
        if ($token -and $code -eq 403) { $text += ' - the token may not write to this repository' }
        if ($token -and $code -eq 404) { $text += ' - support.json is not on main yet, or the token does not see the repository' }
        throw $text
    }
    finally { $w.Dispose() }
}

function Overlay([string]$key, [string]$need) {
    $s = (Web "$Site/overlay/data.php?NWSL=1&key=$key&md5sum=0&md5overlaydata=0&startedat=0&lastupdate=0").Trim()
    try { $v = $s | ConvertFrom-Json } catch { throw "Reymit did not send data for '$need'" }
    if (-not $v -or -not $v.PSObject.Properties[$need]) { throw "Reymit sent nothing about '$need': is it the right link?" }
    $v
}

# Whole toman. What cannot be read counts as nothing: one odd number must not break the page for everybody.
function Toman($v) {
    $n = [decimal]0
    if ([decimal]::TryParse(("$v" -replace ',', ''), [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$n) -and $n -gt 0 -and $n -lt 1e15) { [int64][Math]::Floor($n) } else { [int64]0 }
}

function Sync($keys) {
    # Half an answer must not empty the page: only a clear "no" takes the goal away.
    $g = (Overlay $keys.goal 'goal').goal; $all = (Overlay $keys.list 'transactions').transactions
    if (-not ($g.have -is [string]) -or -not $g.have -or ($g.have -eq 'yes' -and (-not $g.name -or (Toman $g.goalamount) -eq 0))) { throw 'Reymit sent a goal that cannot be read' }
    if (-not ($all -is [array])) { throw 'Reymit sent a list that cannot be read' }
    $list = @($all | Where-Object { $_ -and "$($_.name)".Trim() })
    [array]::Reverse($list) # the overlay shows the last one first
    $had = Web "$Api/${file}?ref=main" $keys.token | ConvertFrom-Json
    $old = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String(($had.content -replace '\s', ''))) | ConvertFrom-Json
    $goal = $null
    $note = Join-Path $dir 'title.json'
    if ($g.have -eq 'yes') {
        # Reymit knows one title only. The English one is written by hand and stays with it, also when the goal was away for a while.
        $was = if ($old.goal) { $old.goal } elseif (Test-Path $note) { Get-Content $note -Raw | ConvertFrom-Json }
        $title = if ($was -and $was.title_fa -eq "$($g.name)") { "$($was.title)" } else { '' }
        $null = New-Item -ItemType Directory -Force $dir; @{ title = $title; title_fa = "$($g.name)" } | ConvertTo-Json | Set-Content $note -Encoding UTF8
        $goal = [ordered]@{ title = $title; title_fa = "$($g.name)"; raised = (Toman $g.donated); target = (Toman $g.goalamount) }
    }
    $people = @($list | Select-Object -First 60 | ForEach-Object {
        # The overlay puts names into the page as HTML, the app as plain text. Other currencies: the name without a number.
        $sum = if (-not $_.currency -or $_.currency -eq 'Toman') { if ($null -ne $_.real_amount) { Toman $_.real_amount } else { Toman $_.amount } } else { [int64]0 }
        [ordered]@{ name = [Net.WebUtility]::HtmlDecode("$($_.name)").Trim(); amount = $sum }
    })
    $new = [ordered]@{ goal = $goal; people = $people }
    # -eq would miss capitals and half-spaces.
    if ([string]::Equals(($new | ConvertTo-Json -Depth 5 -Compress), ($old | ConvertTo-Json -Depth 5 -Compress), [StringComparison]::Ordinal)) { return 'Nothing new' }
    $body = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes((($new | ConvertTo-Json -Depth 5) -replace "`r", '') + "`n"))
    $null = Web "$Api/$file" $keys.token (@{ message = 'Update the supporters'; content = $body; sha = $had.sha; branch = 'main' } | ConvertTo-Json)
    "Updated: $($people.Count) supporters"
}

if ($Remove) {
    Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue
    foreach ($f in 'keys.json', 'last.txt', 'title.json') { Remove-Item (Join-Path $dir $f) -ErrorAction SilentlyContinue }
    if (Get-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue) { throw 'The keys are gone, but the task is still there: run this again as administrator' }
    Remove-Item (Join-Path $dir 'support.ps1') -ErrorAction SilentlyContinue
    'Removed. The token still exists on GitHub: delete it there, too.'; return
}

$store = Join-Path $dir 'keys.json'
if ($Run) {
    $say = try { $k = Get-Content $store -Raw | ConvertFrom-Json; Sync @{ goal = (Unlock $k.goal); list = (Unlock $k.list); token = (Unlock $k.token) } } catch { "Failed: $($_.Exception.Message)" }
    "$(Get-Date -Format s) $say" | Set-Content (Join-Path $dir 'last.txt'); $say; if ("$say" -like 'Failed*') { exit 1 }; return
}

function AskKey([string]$what) {
    $s = Read-Host "Link of the $what overlay (reymit.ir/overlay/?key=...)"
    if ($s -notmatch 'key=([^&\s]+)') { throw 'There is no key in this link' }
    $Matches[1]
}
$keys = @{ goal = (AskKey 'goal'); list = (AskKey 'supporters') }
'Now a GitHub token: github.com/settings/personal-access-tokens/new, only the repository vox-io, permission "Contents: Read and write".'
do {
    $keys.token = (New-Object Net.NetworkCredential('', (Read-Host 'Token (paste with a right click, not Ctrl+V)' -AsSecureString))).Password.Trim()
    $ok = $keys.token -match '^[A-Za-z0-9_]{20,}$'; if (-not $ok) { 'That is not a token. Paste it with a right click.' }
} until ($ok)
Sync $keys # nothing is kept unless this works

$null = New-Item -ItemType Directory -Force $dir
@{ goal = (Lock $keys.goal); list = (Lock $keys.list); token = (Lock $keys.token) } | ConvertTo-Json | Set-Content $store
$own = Join-Path $dir 'support.ps1'; if ($PSCommandPath -ne $own) { Copy-Item $PSCommandPath $own -Force }
$act = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$own`" -Run"
$when = New-ScheduledTaskTrigger -Once -At (Get-Date).AddHours(3) -RepetitionInterval (New-TimeSpan -Hours 3)
$how = New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 10)
$null = Register-ScheduledTask -TaskName $name -Action $act -Trigger $when -Settings $how -Force
"Done. It runs every 3 hours while this computer is on. What happened last: $(Join-Path $dir 'last.txt')"
