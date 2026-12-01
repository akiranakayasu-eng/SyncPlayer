# Makes av-test.mp4 (10 s: once a second a white flash of 2 frames and a 1 kHz beep, at the same
# moment) and av-test.syncshow, to measure how far the sound is from the picture.
#   powershell -ExecutionPolicy Bypass -File make-av-test.ps1 [-Folder DIR] [-Volume 0.5]
param([string]$Folder = (Join-Path $PSScriptRoot 'av-test'), [double]$Volume = 0.5)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Folder | Out-Null
$movie = Join-Path $Folder 'av-test.mp4'
$flash = "drawbox=x=0:y=0:w=iw:h=ih:color=white:t=fill:enable='lt(mod(t+0.001,1),0.066)'"
$beep = "aevalsrc='if(lt(mod(t,1),0.066),$Volume*sin(2*PI*1000*t),0)':s=48000:d=10"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "color=c=black:size=1280x720:rate=30:duration=10" -f lavfi -i $beep -vf $flash -c:v libx264 -preset medium -crf 18 -g 1 -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $movie
if ($LASTEXITCODE -ne 0) { throw 'ffmpeg failed' }
$show = '{ "version": 3, "id": "AV-TEST", "clips": [ { "id": "c1", "path": "av-test.mp4" } ], "seats": [ { "id": "seat-a", "name": "A", "outputs": [ { "id": "screen-1", "name": "Screen 1", "layers": [ { "id": "layer-1", "clipID": "c1" } ] } ] } ] }'
[IO.File]::WriteAllText((Join-Path $Folder 'av-test.syncshow'), $show, (New-Object Text.UTF8Encoding($false)))
"made $movie and av-test.syncshow"
