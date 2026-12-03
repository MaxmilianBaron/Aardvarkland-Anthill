"""Export the existing game icon for native desktop package formats."""
from pathlib import Path
import struct
import sys

data = Path("assets/aardvarkland.ico").read_bytes()
images = {}
for index in range(struct.unpack_from("<H", data, 4)[0]):
    w, _, _, _, _, _, size, pos = struct.unpack_from("<BBBBHHII", data, 6 + 16 * index)
    image = data[pos:pos + size]
    if image.startswith(b"\x89PNG\r\n\x1a\n"):
        images[w or 256] = image
output = Path(sys.argv[1])
if output.suffix == ".png":
    output.write_bytes(images[256])
elif output.suffix == ".icns":
    chunks = []
    for dimension, kind in [(16, b"icp4"), (32, b"icp5"), (128, b"ic07"), (256, b"ic08")]:
        body = images[dimension]
        chunks.append(kind + struct.pack(">I", 8 + len(body)) + body)
    contents = b"".join(chunks)
    output.write_bytes(b"icns" + struct.pack(">I", 8 + len(contents)) + contents)
else:
    raise ValueError("Expected PNG or ICNS")
