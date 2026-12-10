import subprocess
import unittest
from unittest.mock import call, patch

from cbpf_remote_verification.linux_packages import install_packages
from cbpf_remote_verification.gui import prepare_gui, gui_settings
from pathlib import Path


class PackageSetupTests(unittest.TestCase):
    install = ["sudo", "apt-get", "install", "-y", "--no-install-recommends", "libxkbcommon-x11-0"]
    update = ["sudo", "apt-get", "update"]

    def test_normal_install_does_not_refresh(self):
        with patch("cbpf_remote_verification.linux_packages.subprocess.run") as run:
            run.return_value.returncode = 0
            install_packages(["libxkbcommon-x11-0"])
            run.assert_called_once_with(self.install)

    def test_missing_index_refreshes_and_retries_once(self):
        with patch("cbpf_remote_verification.linux_packages.subprocess.run") as run:
            run.side_effect = [subprocess.CompletedProcess(self.install, 100),
                               subprocess.CompletedProcess(self.update, 0),
                               subprocess.CompletedProcess(self.install, 0)]
            install_packages(["libxkbcommon-x11-0"])
            self.assertEqual(run.call_args_list, [call(self.install), call(self.update, check=True),
                                                 call(self.install, check=True)])

    def test_failed_refresh_does_not_retry_install(self):
        with patch("cbpf_remote_verification.linux_packages.subprocess.run") as run:
            run.side_effect = [subprocess.CompletedProcess(self.install, 100),
                               subprocess.CalledProcessError(100, self.update)]
            with self.assertRaises(subprocess.CalledProcessError) as error:
                install_packages(["libxkbcommon-x11-0"])
            self.assertEqual(error.exception.cmd, self.update)
            self.assertEqual(run.call_args_list, [call(self.install), call(self.update, check=True)])

    def test_failed_second_install_is_not_retried(self):
        with patch("cbpf_remote_verification.linux_packages.subprocess.run") as run:
            run.side_effect = [subprocess.CompletedProcess(self.install, 100),
                               subprocess.CompletedProcess(self.update, 0),
                               subprocess.CalledProcessError(100, self.install)]
            with self.assertRaises(subprocess.CalledProcessError) as error:
                install_packages(["libxkbcommon-x11-0"])
            self.assertEqual(error.exception.cmd, self.install)
            self.assertEqual(run.call_count, 3)

    def test_linux_gui_setup_uses_shared_package_install(self):
        # Do not change the process-global os.name: patch the GUI module's reference.
        with patch("cbpf_remote_verification.gui.os") as os_module, \
             patch("cbpf_remote_verification.gui.install_packages") as install, \
             patch("cbpf_remote_verification.gui.record"):
            os_module.name = "posix"
            with prepare_gui(gui_settings({}), Path("cbpf-remote"), True) as binary:
                self.assertEqual(binary, Path("cbpf-remote"))
            install.assert_called_once_with(["libxkbcommon-x11-0"])
