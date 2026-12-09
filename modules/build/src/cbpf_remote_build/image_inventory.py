"""Report actual build-image contents, not estimated layer sizes."""

import json
from pathlib import Path
import subprocess


def allocated_bytes(path: str) -> int:
    result = subprocess.check_output(["du", "-sx", "-B1", path], text=True)
    return int(result.split()[0])


def main():
    directories = ["/usr/local/rustup", "/usr/local/cargo/bin",
                   "/usr/local/cargo/registry/index", "/usr/local/cargo/registry/src",
                   "/usr/local/cargo/registry/cache", "/opt/remote-target",
                   "/opt/remote-target/debug/deps", "/opt/remote-target/debug/build",
                   "/usr/lib", "/usr/bin", "/usr/local/lib", "/usr/include", "/usr/share"]
    sizes = {p: allocated_bytes(p) for p in directories if Path(p).exists()}
    packages = subprocess.check_output(
        ["dpkg-query", "-W", "-f=${Package}\t${Installed-Size}\n"], text=True)
    installed = sorted(
        ((name, int(size)) for line in packages.splitlines()
         if (fields := line.split("\t")) and len(fields) == 2
         for name, size in [fields] if size.isdigit()),
        key=lambda pair: pair[1], reverse=True)
    print("IMAGE_INVENTORY", json.dumps({
        "allocated_bytes": sizes,
        "package_count": len(installed),
        "largest_packages_kib": installed[:30],
        "rust_components": subprocess.check_output(
            ["rustup", "component", "list", "--installed"], text=True).splitlines(),
        "graphics_packages": [name for name, _ in installed
                              if any(fragment in name for fragment in
                                     ("mesa", "llvm", "libgl", "libdrm"))],
    }), flush=True)


if __name__ == "__main__":
    main()
