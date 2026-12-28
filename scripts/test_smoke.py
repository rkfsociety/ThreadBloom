import subprocess
import tempfile
from pathlib import Path
import unittest
from unittest import mock

import android_smoke


class SmokeWaitTests(unittest.TestCase):
    def test_victory_requires_restored_art_not_empty_rack(self):
        frame = bytearray([240, 235, 230, 255] * (720 * 1440))
        self.assertFalse(android_smoke.victory_visible(bytes(frame)))
        for y in range(200, 600, 4):
            for x in range(150, 570, 4):
                i = 4 * (y * 720 + x)
                frame[i:i+3] = bytes([220, 100, 150])
        self.assertFalse(android_smoke.victory_visible(bytes(frame)))
        for y in range(1050, 1090, 4):
            for x in range(140, 230, 3):
                i = 4 * (y * 720 + x)
                frame[i:i+3] = bytes([250, 195, 110])
        self.assertFalse(android_smoke.victory_visible(bytes(frame)))
        for y in range(873, 893, 4):
            for x in range(150, 570, 4):
                i = 4 * (y * 720 + x)
                frame[i:i+3] = bytes([238+x%7, 217+y%5, 180])
        self.assertTrue(android_smoke.victory_visible(bytes(frame)))
        for y in range(873, 893, 4):
            for x in range(150, 570, 4):
                i = 4 * (y * 720 + x)
                frame[i:i+3] = bytes([x % 256, y % 256, 0])
        self.assertFalse(android_smoke.victory_visible(bytes(frame)))

    def test_map_detector_uses_header_title(self):
        frame = bytearray([240, 235, 230, 255] * (720 * 1440))
        self.assertFalse(android_smoke.map_visible(frame))
        for y in range(65, 120, 3):
            for x in range(150, 440, 3):
                i = 4 * (y * 720 + x)
                frame[i:i+3] = bytes([80, 65, 70])
        self.assertFalse(android_smoke.map_visible(frame))
        for y in range(625, 695, 4):
            for x in range(280, 440, 4):
                i = 4 * (y * 720 + x)
                frame[i:i+3] = bytes([220, 48, 80])
        self.assertTrue(android_smoke.map_visible(frame))

    def test_save_rgba_frame_is_png(self):
        with tempfile.TemporaryDirectory() as directory:
            with mock.patch.object(android_smoke, "OUT", Path(directory)):
                android_smoke.save_rgba_frame("test", b"\xff\x00\x00\xff", 1, 1)
            self.assertTrue((Path(directory) / "test.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n"))

    def test_anr_and_crash_detection_ignores_old_and_other_events(self):
        old = f"1 am_anr: {android_smoke.PACKAGE}"
        new = f"2 am_crash: {android_smoke.PACKAGE}"
        log = f"{old}\n{new}\n3 am_anr: another.app\n".encode()
        with mock.patch.object(android_smoke, "adb", return_value=log):
            self.assertEqual(android_smoke.failure_events(), {old, new})
            with self.assertRaisesRegex(RuntimeError, "ANR or crash"):
                android_smoke.check_no_failures({old})
            android_smoke.check_no_failures({old, new})

    def test_rejection_preserves_picture_and_slots(self):
        before = bytes(720 * 1440 * 4)
        after = bytearray(before)
        after[(1150 * 720 + 200) * 4] = 1
        self.assertTrue(android_smoke.unchanged_board_and_slots(before, after))
        for y in (460, 750, 1420):
            after[y * 720 * 4] = 1
            self.assertFalse(android_smoke.unchanged_board_and_slots(before, after))
            after[y * 720 * 4] = 0

    def test_explicit_activity_across_upgrade(self):
        for activity in ("android.app.NativeActivity", ".BloomActivity"):
            component = android_smoke.PACKAGE + "/" + activity
            with mock.patch.object(android_smoke, "adb", side_effect=[
                ("priority=0\n" + component + "\n").encode(), b"Status: ok", b""
            ]) as adb, mock.patch.object(android_smoke.time, "sleep"):
                android_smoke.start()
                self.assertEqual(adb.call_args_list[1].args[-2:], ("-n", component))

    def test_unresolved_intent_fails_before_polling(self):
        with mock.patch.object(android_smoke, "adb", side_effect=[
            (android_smoke.PACKAGE + "/.BloomActivity").encode(),
            b"Error: Activity not started, unable to resolve Intent"
        ]):
            with self.assertRaisesRegex(RuntimeError, "Launcher failed"):
                android_smoke.start()

    def test_process_appears_after_retries(self):
        responses = [b"", subprocess.CalledProcessError(1, "adb"), b"4321\n"]
        with mock.patch.object(android_smoke, "adb", side_effect=responses), \
                mock.patch.object(android_smoke.time, "sleep"):
            self.assertEqual(android_smoke.wait_for_process(timeout=15), b"4321")

    def test_timeout_dumps_logcat_and_raises(self):
        seen = []

        def fake_adb(*args):
            seen.append(args)
            return b"tail of log" if args[0] == "logcat" else b""

        with mock.patch.object(android_smoke, "adb", side_effect=fake_adb), \
                mock.patch.object(android_smoke.time, "monotonic",
                                  side_effect=[0.0, 99.0]), \
                mock.patch.object(android_smoke.time, "sleep"):
            with self.assertRaisesRegex(RuntimeError, f"did not appear within {android_smoke.PROCESS_TIMEOUT}s"):
                android_smoke.wait_for_process()
        self.assertIn(("logcat", "-d", "-t", "200"), seen)
        self.assertIn(("shell", "pidof", android_smoke.PACKAGE), seen)
        self.assertIn(("shell", "dumpsys", "activity", "activities"), seen)

    def test_logcat_failure_does_not_mask_error(self):
        def fake_adb(*args):
            if args[0] == "logcat":
                raise subprocess.CalledProcessError(1, "adb")
            return b""

        with mock.patch.object(android_smoke, "adb", side_effect=fake_adb), \
                mock.patch.object(android_smoke.time, "monotonic",
                                  side_effect=[0.0, 99.0]), \
                mock.patch.object(android_smoke.time, "sleep"):
            with self.assertRaisesRegex(RuntimeError, f"did not appear within {android_smoke.PROCESS_TIMEOUT}s"):
                android_smoke.wait_for_process()


if __name__ == "__main__":
    unittest.main()

