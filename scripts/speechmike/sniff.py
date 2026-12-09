"""Print the raw HID reports of a Philips SpeechMike, to learn its button codes.

Diagnostic for the planned SpeechMike button support. Nothing is sent anywhere.

Usage (Windows, SpeechExec and Dragon closed):
    pip install hidapi
    python scripts/speechmike/sniff.py
Press each button one at a time and note which lines it prints (press and
release). Ctrl+C to stop. `--log FILE` also writes the lines to a file.
"""

import argparse
import time

import hid

PHILIPS_VENDOR_ID = 0x0911


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--log", help="also append the output to this file")
    parser.add_argument(
        "--vendor",
        type=lambda text: int(text, 16),
        default=PHILIPS_VENDOR_ID,
        help="USB vendor id in hex (default 0911, Philips)",
    )
    args = parser.parse_args()
    log = open(args.log, "a", encoding="utf-8") if args.log else None

    def out(line: str) -> None:
        print(line, flush=True)
        if log is not None:
            log.write(line + "\n")
            log.flush()

    devices = [d for d in hid.enumerate() if d["vendor_id"] == args.vendor]
    if not devices:
        out(f"No HID device with vendor id {args.vendor:04x}. Devices seen:")
        for d in hid.enumerate():
            out(f'  {d["vendor_id"]:04x}:{d["product_id"]:04x} {d["product_string"]}')
        return

    handles = []
    for index, d in enumerate(devices):
        out(
            f'[{index}] {d["product_string"]} pid={d["product_id"]:04x} '
            f'usage_page={d["usage_page"]:04x} usage={d["usage"]:02x} '
            f'interface={d["interface_number"]}'
        )
        try:
            handle = hid.device()
            handle.open_path(d["path"])
            handle.set_nonblocking(True)
            handles.append((index, handle))
        except OSError as error:
            # Windows keeps keyboard and mouse collections for itself.
            out(f"    not opened: {error}")

    out("Press the buttons one at a time (Ctrl+C to stop)")
    start = time.monotonic()
    try:
        while True:
            for index, handle in handles:
                data = handle.read(64)
                if data:
                    hexa = " ".join(f"{byte:02x}" for byte in data)
                    out(f"{time.monotonic() - start:8.3f}s [{index}] {hexa}")
            time.sleep(0.005)
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
