import re, sys
t = sorted(int(m) / 1000 for m in re.findall(r'quadro_us=(\d+)', open(sys.argv[1], errors='replace').read()))
if t:
    print(f"quadros={len(t)} mediana={t[len(t)//2]:.1f}ms p90={t[len(t)*9//10]:.1f}ms max={t[-1]:.1f}ms")
else:
    print("sem quadros")
