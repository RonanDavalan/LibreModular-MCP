# Ce que le moteur `stellarium` ajoute à son état, à la suite de `media.page.py` : le ciel du dernier rendu.


def more_state(state, work_dir):
    import json
    import os

    try:
        with open(os.path.join(work_dir, RECORD), encoding="utf-8") as handle:
            state["sky"] = json.load(handle)["sky"]
    except (OSError, ValueError, KeyError):
        state["sky"] = None
