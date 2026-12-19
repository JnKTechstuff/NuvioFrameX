# Build low-poly drive-in room assets without Blender.
$root = Join-Path $PSScriptRoot '..\..\crates\fp-render\rooms'
$seasons = @{ summer=@(34,92,48); fall=@(126,66,28); winter=@(72,104,130); spring=@(54,112,78) }
function V([single]$x,[single]$y,[single]$z,[byte]$flags=0) { ,@($x,$y,$z,0.5,0.5,$flags,220,64,0) }
function Cube([single]$cx,[single]$cy,[single]$cz,[single]$sx,[single]$sy,[single]$sz,[byte]$flags=0) {
    $v=@(); foreach($p in @(@(-1,-1,-1),@(1,-1,-1),@(1,1,-1),@(-1,1,-1),@(-1,-1,1),@(1,-1,1),@(1,1,1),@(-1,1,1))) { $v += V ([single]($cx+$p[0]*$sx)) ([single]($cy+$p[1]*$sy)) ([single]($cz+$p[2]*$sz)) $flags }
    [pscustomobject]@{ v=$v; i=@(0,1,2,0,2,3,4,6,5,4,7,6,0,4,5,0,5,1,3,2,6,3,6,7,1,5,6,1,6,2,0,3,7,0,7,4); p=@(@(0,0,0,0)) }
}
function Quad([single]$x0,[single]$y0,[single]$z0,[single]$x1,[single]$y1,[single]$z1,[byte]$flags=0) {
    [pscustomobject]@{ v=@($(V $x0 $y0 $z0 $flags),$(V $x1 $y0 $z0 $flags),$(V $x1 $y1 $z1 $flags),$(V $x0 $y1 $z1 $flags)); i=@(0,1,2,0,2,3); p=@(@(0,0,0,0)) }
}
function Mesh-Bytes($m,$bw) {
    $bw.Write([uint32]0);$bw.Write([uint32]0);$bw.Write([single]0);$bw.Write([single]100)
    $bw.Write([uint32]$m.v.Count);$bw.Write([uint32]$m.i.Count);$bw.Write([uint32]$m.p.Count)
    foreach($v in $m.v){$bw.Write([single]$v[0]);$bw.Write([single]$v[1]);$bw.Write([single]$v[2]);$bw.Write([single]$v[3]);$bw.Write([single]$v[4]);$bw.Write([byte]$v[5]);$bw.Write([byte]$v[6]);$bw.Write([byte]$v[7]);$bw.Write([byte]$v[8])}
    foreach($i in $m.i){$bw.Write([uint32]$i)}; foreach($p in $m.p){foreach($n in $p){$bw.Write([single]$n)}}
}
function Texture($path,$rgb){$b=[Collections.Generic.List[byte]]::new();foreach($x in [Text.Encoding]::ASCII.GetBytes("P6`n64 64`n255`n")){$b.Add($x)};for($n=0;$n -lt 4096;$n++){foreach($x in $rgb){$b.Add([byte]$x)}};[IO.File]::WriteAllBytes($path,$b.ToArray())}
foreach($season in $seasons.Keys){
    $dir=Join-Path $root "drivein-$season";New-Item -ItemType Directory -Force $dir|Out-Null
    $meshes=@($(Quad -14 0 -14 14 0 18),$(Quad -6.5 2 -8 6.5 7.5 -8 128),$(Cube 0 8.1 -7.7 4.5 .8 .25 64),$(Cube -4.7 4 -7.7 .18 3 .18),$(Cube 4.7 4 -7.7 .18 3 .18))
    $car=Cube 0 .75 0 1.15 .55 1.75;$cars=@();$n=0;foreach($z in @(2.5,6.5,10.5)){foreach($x in @(-9,-6,-3,0,3,6,9)){$cars+=,@($x,.75,$z,@(-.03,.02,-.01,.04,-.02,.01)[$n%6]);$n++}};$car.p=$cars;$meshes+=$car
    $ms=[IO.MemoryStream]::new();$bw=[IO.BinaryWriter]::new($ms);$bw.Write([Text.Encoding]::ASCII.GetBytes('FPXC'));$bw.Write([uint32]4);$bw.Write([uint32]$meshes.Count);$bw.Write([uint32]4294967295);foreach($m in $meshes){Mesh-Bytes $m $bw};$bw.Flush();[IO.File]::WriteAllBytes((Join-Path $dir 'cinema.bin'),$ms.ToArray());$bw.Dispose();$ms.Dispose();Texture (Join-Path $dir 'cinema-hall.jpg') $seasons[$season]
    $json=@{screen_width=13;screen_height=5.5;screen_center=@(0,4.75,-8);max_curvature=0;seats=@(@(0,1.35,2.5),@(0,1.35,6.5),@(0,1.35,10.5))}|ConvertTo-Json -Depth 4
    [IO.File]::WriteAllText((Join-Path $dir 'params.json'),$json,(New-Object Text.UTF8Encoding($false)))
}
