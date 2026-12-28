"""libraries.py TARGET FILE... : copies every library that these files need into TARGET, but not those that belong to the system, and makes them
find each other there. The search path for the originals is LD_LIBRARY_PATH."""
import pathlib, re, shutil, struct, subprocess, sys

# Left to the system: every desktop has them, and they have to fit its kernel, graphics driver or font settings
# (after the list of the AppImage project, github.com/AppImage/pkg2appimage/blob/master/excludelist). Not libvulkan: mpv and ffmpeg do not start without it, and
# not everybody has it; it finds the drivers of the system from here, too.
SYSTEM = re.compile(r"^(ld-linux.*|libc|libm|libmvec|libdl|librt|libpthread|libresolv|libutil|libGL|libEGL|libGLX|libGLdispatch|libOpenGL|libdrm|libgbm"
                    r"|libX11|libX11-xcb|libxcb|libwayland-client|libfontconfig|libfreetype|libharfbuzz|libexpat|libz)\.so")


def needed(file):
    told = subprocess.run(["ldd", str(file)], capture_output=True, text=True, env={**__import__("os").environ, "LC_ALL": "C"}).stdout
    missing = [line.split()[0] for line in told.splitlines() if "not found" in line]
    return dict(re.findall(r"^\s*(\S+) => (/\S+)", told, re.M)), missing


def mend(file):
    """In the table of an ELF file: a library that is asked for by its place becomes one by its name, and RUNPATH becomes RPATH (else the
    folder of the program would not be searched for what that library needs)."""
    data = bytearray(file.read_bytes())
    if data[:5] != b"\x7fELF\x02":
        return []
    at, size, count = struct.unpack_from("<Q", data, 32)[0], *struct.unpack_from("<HH", data, 54)
    heads = [struct.unpack_from("<IIQQQQQQ", data, at + number * size) for number in range(count)]
    place = lambda address: next(address - h[3] + h[2] for h in heads if h[0] == 1 and h[3] <= address < h[3] + h[5])
    dynamic = next((h for h in heads if h[0] == 2), None)
    if dynamic is None:
        return []
    entries = [(offset, *struct.unpack_from("<QQ", data, offset)) for offset in range(dynamic[2], dynamic[2] + dynamic[5], 16)]
    strings = place(next(value for _, tag, value in entries if tag == 5))
    done = []
    for offset, tag, value in entries:
        if tag == 0:
            break
        if tag == 29:
            struct.pack_into("<Q", data, offset, 15)
            begin = strings + value
            path = bytes(data[begin:data.index(0, begin)])
            if path.startswith(b"/") and len(path) >= 7:
                # (A folder of this computer: its own folder in place of it.)
                data[begin:begin + len(path)] = b"$ORIGIN".ljust(len(path), b"\0")
            done.append("runpath")
        elif tag == 1:
            begin = strings + value
            name = bytes(data[begin:data.index(0, begin)])
            if b"/" in name:
                # (Its name is the end of the same text: only the place in the table changes.)
                struct.pack_into("<Q", data, offset + 8, value + name.rindex(b"/") + 1)
                done.append(name.decode())
    if done:
        file.write_bytes(data)
    return done


def main():
    target = pathlib.Path(sys.argv[1])
    target.mkdir(parents=True, exist_ok=True)
    waiting, seen, lost = [pathlib.Path(name) for name in sys.argv[2:]], {}, set()
    while waiting:
        file = waiting.pop()
        found, missing = needed(file)
        lost.update(missing)
        for name, place in found.items():
            name = pathlib.Path(name).name
            if name not in seen and not SYSTEM.match(name):
                seen[name] = place
    # Asked for by a place that is not there on this computer: beside the others.
    import os
    for name in sorted(lost):
        short = pathlib.Path(name).name
        places = [pathlib.Path(folder) / short for folder in os.environ.get("LD_LIBRARY_PATH", "").split(":") if folder]
        place = next((place for place in places if place.exists()), None)
        if place is None:
            sys.exit(f"missing here: {name}")
        seen[short] = str(place)
        more, _ = needed(place)
        seen.update({key: value for key, value in more.items() if key not in seen and not SYSTEM.match(key)})
    for name, place in sorted(seen.items()):
        shutil.copyfile(os.path.realpath(place), target / name)
        (target / name).chmod(0o755)
    for file in target.rglob("*"):
        if file.is_file() and not file.is_symlink() and (done := mend(file)):
            print("mended:", file.name, *done)
    print("libraries:", len(seen))


main()
