"""Install the existing hosted Linux verification prerequisites."""
import subprocess


def install_packages(packages: list[str]) -> None:
    install = ["sudo", "apt-get", "install", "-y", "--no-install-recommends", *packages]
    result = subprocess.run(install)
    if result.returncode:
        # Hosted runners can carry stale or missing package lists.
        print(f"Package install exited {result.returncode}; refreshing index once.", flush=True)
        subprocess.run(["sudo", "apt-get", "update"], check=True)
        subprocess.run(install, check=True)
