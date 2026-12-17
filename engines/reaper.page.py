# reaper.page.py — ce que l'état du moteur `reaper` ajoute, à la suite de `media.page.py` et de
# `sound.measure.py` : la mesure du dernier rendu et le montage tel que le dernier script l'a laissé.
import json


def measure_output(path):
    return measure(path)


def more_state(state, work_dir):
    import os

    try:
        with open(os.path.join(work_dir, "project.json"), encoding="utf-8") as handle:
            state["project"] = json.load(handle)
    except FileNotFoundError:
        state["project"] = None
