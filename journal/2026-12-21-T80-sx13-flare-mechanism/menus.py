"""T80: list PCSX2 menu items (as paths) over AT-SPI, to find one to press with c6's press.py.
usage: python3 menus.py PID [substring]   (start the copy with QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1 QT_ACCESSIBILITY=1)"""
import sys
sys.path.insert(0, '/home/rycs/repos/openmx/research/journal/2026-10-20-c6-c6-recording2-capture/playback')
import atspi_lib as A

app = A.app_of(int(sys.argv[1]))
want = sys.argv[2].lower() if len(sys.argv) > 2 else ''


def walk(node, path, depth=14):
    if depth == 0:
        return
    try:
        n = node.get_child_count()
    except Exception:
        return
    for i in range(n):
        try:
            c = node.get_child_at_index(i)
            role, name = c.get_role_name(), c.get_name()
        except Exception:
            continue
        p = path
        if role in ('menu item', 'menu') and name:
            p = path + [name]
            if want in name.lower():
                print('/'.join(p))
        walk(c, p, depth - 1)


walk(app, [])
