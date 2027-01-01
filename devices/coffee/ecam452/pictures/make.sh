#!/bin/sh
# make.sh STEP...: makes the pictures again, two jobs at a time. PYTHON needs bpy, numpy and pillow. Without a step all of them, in this order.
# What is in `work` already is made again only by a step that is named.
cd "$(dirname "$0")" || exit 1
PYTHON=${PYTHON:-python3}; export TH="${TH:-2}"
run() { nice xargs -P 2 -L 1 "$PYTHON" -W ignore; }
step() {
    case $1 in
    textures) for n in tex tex2 tex3; do "$PYTHON" $n.py; done ;;
    drinks) "$PYTHON" -c 'import store; print(*(f"drinks.py {n} 400 520 40 m/{n}" for n in store.names("DRINKS")), sep="\n")' | run ;;
    vessels) printf '%s\n' 'cups.py esp' 'cups.py cof' 'cups.py togo' 'cups.py cam' 'cups.py cap' 'cups.py fw' 'glasses.py water' 'glasses.py cold' 'glasses.py tall' 'glasses.py bowl' drops.py steam.py grind.py coil.py | run ;;
    care) printf 'care.py %s\n' 'm machine unit flap tank tankopen tankopenfull tanklid tankfull tray pucks cup filter bottletilt' \
            "m $(seq -f bin%g -s ' ' 0 11)" 'z machine unit milknoknob vessel vesselfull vesselwater flap milk spout' "z $(seq -f knob%g -s ' ' 0 11)" \
            'r machine unit tank brewunit' 'h machine beans hopperlid funnelflap bean0 bean1 bean2 funnelopen scoop scooptip' | run ;;
    brew) nice "$PYTHON" -W ignore brew.py ;;
    metal) "$PYTHON" -W ignore metal.py 64 ;;
    films) printf 'films.py %s\n' espresso coffee togo latte water flatwhite cappu cold grind heat rinse scale | run
        printf 'guides.py %s\n' milkclean tank grounds milkin milkout spoutin spoutout cupin filterin descaler brewunit beansin powder circuit | run ;;
    parts) printf '%s\n' export.py finish.py dew.py | run ;;
    pages) "$PYTHON" pages.py ;;
    *) echo "unknown step $1" >&2; exit 2 ;;
    esac
}
for one in "${@:-textures drinks vessels care brew metal films parts pages}"; do for own in $one; do step "$own"; done; done
