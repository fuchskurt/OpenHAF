#!/bin/sh
# make.sh STEP...: makes the pictures again, two jobs at a time. PYTHON needs bpy, numpy and pillow. Without a step all of them, in this order.
# What is in `work` already is made again only by a step that is named.
cd "$(dirname "$0")" || exit 1
PYTHON=${PYTHON:-python3}; export TH="${TH:-2}"
one() { nice "$PYTHON" -W ignore -m "render.$@"; }
run() { sed 's/^/render./' | nice xargs -P 2 -L 1 "$PYTHON" -W ignore -m; }
step() {
    case $1 in
    textures) for n in drinks films milk; do one surfaces.$n; done ;;
    drinks) "$PYTHON" -c 'from render.common import store; print(*(f"drinks.drinks {n} 400 520 40 m/{n}" for n in store.names("DRINKS")), sep="\n")' | run ;;
    vessels) printf 'vessels.%s\n' 'cups esp' 'cups cof' 'cups togo' 'cups cam' 'cups cap' 'cups fw' 'glasses water' 'glasses cold' 'glasses tall' \
            'glasses bowl' drops steam grind coil | run ;;
    care) printf 'machine.care %s\n' 'm machine unit flap tank tankopen tankopenfull tanklid tankfull tray pucks cup filter bottletilt' \
            "m $(seq -f bin%g -s ' ' 0 11)" 'z machine unit milknoknob vessel vesselfull vesselwater flap milk spout' "z $(seq -f knob%g -s ' ' 0 11)" \
            'r machine unit tank brewunit' 'h machine beans hopperlid funnelflap bean0 bean1 bean2 funnelopen scoop scooptip' | run ;;
    brew) one machine.brew ;;
    metal) one controls.metal 64 ;;
    films) printf 'films.films %s\n' espresso coffee togo latte water flatwhite cappu cold grind heat rinse scale | run
        printf 'films.guides %s\n' milkclean tank grounds milkin milkout spoutin spoutout cupin filterin descaler brewunit beansin powder circuit | run ;;
    parts) printf '%s\n' drinks.export controls.finish vessels.dew | run ;;
    pages) one pages.pages ;;
    *) echo "unknown step $1" >&2; exit 2 ;;
    esac
}
for one in "${@:-textures drinks vessels care brew metal films parts pages}"; do for own in $one; do step "$own"; done; done
