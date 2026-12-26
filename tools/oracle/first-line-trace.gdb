# Tells what the original's search for a first line does, while a game that the driver holds runs on.
# It reads; it changes no memory but for gdb's own breakpoints. Addresses of vanilla 1.05.
#   gdb -q -batch -p PID -x tools/oracle/first-line-trace.gdb > LOG
# What each line means: docs/evidence/rival-line-refused-v1.md, *The first line, watched*.
set pagination off
set confirm off
set height 0
handle all nostop noprint pass
handle SIGTRAP stop noprint nopass
# The search begins; edx, ecx as called.
break *0x404ce0
commands
silent
printf "search company %d\n", *(int*)($esp+4)
continue
end
# Every town has its worth: the towns and those above nothing.
break *0x404fbf
commands
silent
set $n = *(int*)($esp+0x28)
set $i = 0
while $i < $n
if *(float*)($esp+0x4f8+4*$i) > 0
printf "town %d worth %g at %d %d\n", *(int*)($esp+0x278+4*$i), *(float*)($esp+0x4f8+4*$i), *(int*)($esp+0x778+4*$i), *(int*)($esp+0x9f8+4*$i)
end
set $i = $i + 1
end
printf "towns %d\n", $n
continue
end
# The best pair that is left: esi its worth, 0 if there is none.
break *0x405206
commands
silent
printf "pair worth %d\n", $esi
continue
end
break *0x404c60
commands
silent
printf "try town %d to town %d\n", $ecx, $edx
continue
end
break *0x405246
commands
silent
printf "tried: %d, price %g\n", $eax, *(float*)((int)$esp+0x48+(int)$ebp)
continue
end
# The ways a try fails (0x00402cb0).
break *0x40311c
commands
silent
printf "  stub: %d\n", $eax
continue
end
break *0x403375
commands
silent
printf "  stub at a town: %d\n", $eax
continue
end
break *0x403b02
commands
silent
printf "  way to the bend: %d\n", $eax
continue
end
break *0x403b39
commands
silent
printf "  way from the bend: %d\n", $eax
continue
end
break *0x403da7
commands
silent
printf "  place of the station %g %g in territory %d\n", *(float*)($esp+0x18), *(float*)($esp+0x20), $eax
continue
end
break *0x40404c
commands
silent
printf "  no station: its type or the rights\n"
continue
end
break *0x403df2
commands
silent
printf "  station stands: %d\n", $eax
continue
end
break *0x401460
commands
silent
printf "search says %d\n", $eax
continue
end
continue
