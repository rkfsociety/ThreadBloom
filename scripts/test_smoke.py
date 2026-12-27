import subprocess
import unittest
from unittest import mock

import android_smoke


class SmokeWaitTests(unittest.TestCase):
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
