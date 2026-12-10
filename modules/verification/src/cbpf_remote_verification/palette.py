"""Expected workbench colors from the previously qualified change 0307.

Keep the reference independent of the application. The GUI reports actual
configured style values; this verifier checks them against the fixed reference.
"""

EXPECTED_PALETTES = {
    "dark": {
        "panel": "#252A33",
        "bar": "#1F232B",
        "editor": "#1E222A",
        "faint": "#2C323D",
        "button": "#384050",
        "button_border": "#4A5568",
        "hover": "#455063",
        "border": "#465063",
        "line": "#3A4251",
        "text": "#E4E8EF",
        "secondary": "#B8C3D2",
        "accent": "#3DBFAD",
        "on_accent": "#0F2421",
        "selected": "#24514F",
        "on_selected": "#5FD6C5",
        "link": "#3DBFAD",
        "success": "#7FD396",
        "warning": "#E5B567",
        "error": "#F08A93",
        "status_bar": "#1F232B"
    },
    "light": {
        "panel": "#DDE1E8",
        "bar": "#D0D5DE",
        "editor": "#EDEFF3",
        "faint": "#D5DAE2",
        "button": "#F1F3F7",
        "button_border": "#AAB3C3",
        "hover": "#F8F9FB",
        "border": "#AAB3C3",
        "line": "#C0C7D3",
        "text": "#222833",
        "secondary": "#505B6B",
        "accent": "#13776C",
        "on_accent": "#F4FFFD",
        "selected": "#BCE3DD",
        "on_selected": "#0B5A51",
        "link": "#10675E",
        "success": "#196833",
        "warning": "#7C5000",
        "error": "#A82335",
        "status_bar": "#D0D5DE"
    }
}

def differences(observed):
    if not isinstance(observed, dict):
        return ["No observed palette map"]
    errors = []
    for theme, expected in EXPECTED_PALETTES.items():
        values = observed.get(theme)
        if not isinstance(values, dict):
            errors.append(f"{theme}: missing observation")
            continue
        for role, color in expected.items():
            if values.get(role) != color:
                errors.append(f"{theme}.{role}: expected {color}, observed {values.get(role)}")
        for role in sorted(values.keys() - expected.keys()):
            errors.append(f"{theme}.{role}: unexpected observation")
    for theme in sorted(observed.keys() - EXPECTED_PALETTES.keys()):
        errors.append(f"{theme}: unexpected theme")
    return errors
