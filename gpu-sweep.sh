#!/bin/zsh
# gpu-sweep.sh — what each picture feature costs the GPU: one gpu-trace.sh run per variant,
# each the default picture with one feature taken out (or one diagnostic on), then a table of
# the main passes per variant.
#
#   ./gpu-sweep.sh <tag> [variant ...]      variants: base no-<feature> shade-floor shadow-fast …
#
# A variant "no-X" drops X from the default picture; "env:VAR=val" sets a variable;
# "pic:<switch>" adds a switch. Results: bench-logs/gpu-<tag>-<variant>.txt and a summary.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
tag="${1:?tag}"; shift
FEATURES=(ambient-occlusion fine-shadows bloom sharpen anisotropic light-shafts water-reflections smaa)
variants=("$@")
(( ${#variants} )) || variants=(base ${FEATURES/#/no-} env:NVF_DEBUG_SHADE_FLOOR=1 pic:shadow-filter-hardware)
for v in $variants; do
  feats=($FEATURES); envs=()
  case $v in
    no-*) feats=(${feats:#${v#no-}}) ;;
    env:*) envs=(${v#env:}) ;;
    pic:*) feats+=(${v#pic:}) ;;
  esac
  name=${${v//[:=]/_}//NVF_/}
  pic="--graphics-only ${(j:,:)feats}"
  print -r -- "== $name: $pic ${envs[*]}"
  NVF_STRIP_PICTURE="$pic" "$HERE/gpu-trace.sh" "$tag-$name" $envs > /dev/null 2>&1
  head -1 "$HERE/bench-logs/gpu-$tag-$name.txt" 2>/dev/null
done
print -r -- ""
print -r -- "variant                         busy   opaque-frag  render-cmd0  ssao  transp"
for v in $variants; do
  name=${${v//[:=]/_}//NVF_/}
  f="$HERE/bench-logs/gpu-$tag-$name.txt"
  [[ -s $f ]] || { printf '%-30s  (no trace)\n' $name; continue; }
  python3 -I - "$f" "$name" <<'EOF'
import re, sys
txt = open(sys.argv[1]).read().splitlines()
busy = re.search(r"GPU busy \(merged\) ([\d.]+)", txt[0])
tot = lambda pat: sum(float(l.split()[0]) for l in txt[1:] if re.search(pat, l))
print(f"{sys.argv[2]:<30} {float(busy.group(1)) if busy else 0:6.2f}  {tot(r'Fragment .*main_opaque_pass_3d'):11.2f}  {tot(r'Render Command 0'):11.2f}  {tot(r'ssao'):5.2f}  {tot(r'transparent'):6.2f}")
EOF
done
