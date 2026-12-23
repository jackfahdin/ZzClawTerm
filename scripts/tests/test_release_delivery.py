"""Exercise publication failures with in-memory storage, never live releases."""

from __future__ import annotations

import base64
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "release"))
import artifact_catalog
import generate_release_metadata
import release_channel
import release_provenance
import release_receipt
import snapshot_release
import verify_candidate


class DeliveryTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.dist = self.root / "dist"
        self.dist.mkdir()
        self.version = "2.1.0"
        self.sha = "a" * 40
        for name in artifact_catalog.expected(self.version, include_focal=True):
            (self.dist / name).write_bytes(name.encode())
        for template in generate_release_metadata.updater_artifacts(self.version, include_focal=True).values():
            (self.dist / (template.format(version=self.version) + ".sig")).write_text("signature", encoding="utf-8")
        generate_release_metadata.generate(self.dist, version=self.version, tag="v" + self.version,
                                           base_url=generate_release_metadata.GITHUB_DOWNLOADS, notes="notes",
                                           pub_date="2026-11-07T00:00:00Z", include_focal=True)
        for path in self.dist.glob("*.sig"):
            path.unlink()
        self.info = {"tagName": "v" + self.version, "isDraft": True, "isPrerelease": False, "body": "notes"}

    def test_tag_push_creates_only_missing_draft_and_keeps_existing_notes(self):
        with patch.object(release_channel, "tag_sha", return_value=self.sha), \
                patch.object(release_channel, "api", return_value="") as api, \
                patch.object(release_channel, "gh") as gh, \
                patch.object(release_channel.release_notes, "formal", return_value="notes"), \
                patch.object(release_channel, "release", return_value=self.info):
            with self.assertRaisesRegex(ValueError, "checkout"):
                release_channel.ensure_draft(self.version, "b" * 40)
            gh.assert_not_called()
            release_channel.ensure_draft(self.version, self.sha)
            self.assertIn("--draft", gh.call_args.args)
            self.assertIn("--verify-tag", gh.call_args.args)
            api.side_effect = ["v2.0.0\tfalse", "v2.1.0"]
            release_channel.ensure_draft(self.version, self.sha)
            gh.assert_called_once()

    def test_semver_channel_order_handles_numeric_prereleases_and_build_metadata(self):
        ordered = ["2.0.0-alpha", "2.0.0-alpha.1", "2.0.0-alpha.beta", "2.0.0-beta.2", "2.0.0-beta.11", "2.0.0-rc.1", "2.0.0", "2.0.1"]
        for left, right in zip(ordered, ordered[1:]):
            self.assertLess(release_channel.compare_versions(left, right), 0)
            self.assertGreater(release_channel.compare_versions(right, left), 0)
        self.assertEqual(release_channel.compare_versions("2.0.0+build.1", "2.0.0+build.2"), 0)

    def test_complete_focal_inventory_enters_checksums_without_changing_manifest_keys(self):
        release_channel.validate_candidate(self.dist, self.version)
        hashes = release_channel.checksums(self.dist)
        self.assertEqual(
            {name for name in hashes if "_glibc231" in name},
            {f"ZzClawTerm_{self.version}_linux_{arch}_glibc231{suffix}"
             for arch in ("x64", "arm64") for suffix in (".tar.gz", ".deb")},
        )
        manifest = json.loads((self.dist / "downloads.json").read_text())
        self.assertEqual(set(manifest["platforms"]), set(generate_release_metadata.download_artifacts(self.version)))
        next(self.dist.glob("*glibc231.deb")).write_bytes(b"damaged")
        with self.assertRaisesRegex(ValueError, "checksum mismatch"):
            release_channel.validate_candidate(self.dist, self.version)

    def test_candidate_rejects_incorrect_size_for_portable_package(self):
        path = self.dist / "latest.json"
        manifest = json.loads(path.read_text())
        manifest["platforms"]["windows-x86_64-portable"]["size"] += 1
        path.write_text(json.dumps(manifest))
        with self.assertRaisesRegex(ValueError, "updater size mismatch"):
            release_channel.validate_candidate(self.dist, self.version)

    def test_candidate_notes_must_match_both_manifests_before_upload(self):
        for name in ("latest.json", "downloads.json"):
            path = self.dist / name
            original = path.read_bytes()
            data = json.loads(original)
            data["notes"] = "旧说明"
            path.write_text(json.dumps(data), encoding="utf-8")
            with patch.object(release_channel, "release", return_value=self.info), \
                    patch.object(release_channel, "gh") as gh:
                with self.assertRaisesRegex(ValueError, "release notes differ"):
                    release_channel.stage_github(self.dist, self.version)
                gh.assert_not_called()
            path.write_bytes(original)

    def test_github_staging_reads_back_new_assets_and_rejects_different_existing_bytes(self):
        assets = {}
        def gh(*args):
            if args[1] == "upload":
                path = Path(args[3])
                assets[path.name] = path.read_bytes()
            elif args[1] == "download":
                name = args[args.index("--pattern") + 1]
                out = Path(args[args.index("--dir") + 1])
                (out / name).write_bytes(assets[name])
            else:
                raise AssertionError(args)
        def view(tag):
            return {**self.info, "assets": [{"name": name} for name in assets]}
        with patch.object(release_channel, "gh", side_effect=gh), patch.object(release_channel, "release", side_effect=view):
            release_channel.stage_github(self.dist, self.version)
            self.assertEqual(assets, {p.name: p.read_bytes() for p in self.dist.iterdir()})
            self.info["isDraft"] = False
            release_channel.stage_github(self.dist, self.version)
            assets["SHA256SUMS"] = b"different"
            with self.assertRaisesRegex(ValueError, "readback differs"):
                release_channel.stage_github(self.dist, self.version)

    @unittest.skipUnless(shutil.which("minisign"), "minisign is required for candidate signature integration tests")
    def test_reused_candidate_checks_signatures_for_every_manifest_alias(self):
        public, private = self.root / "test.pub", self.root / "test.key"
        subprocess.run(["minisign", "-G", "-W", "-p", str(public), "-s", str(private)], check=True)
        manifest_path = self.dist / "latest.json"
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        signatures = {}
        aliases = {}
        for platform, template in generate_release_metadata.updater_artifacts(self.version, include_focal=True).items():
            name = template.format(version=self.version)
            if name not in signatures:
                output = self.root / "signature"
                subprocess.run(["minisign", "-Sm", str(self.dist / name), "-s", str(private), "-x", str(output)], check=True)
                signatures[name] = base64.b64encode(output.read_bytes()).decode()
            aliases.setdefault(name, []).append(platform)
            manifest["platforms"][platform]["signature"] = signatures[name]
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        records = self.root / "records"
        records.mkdir()
        for target, variant in artifact_catalog.packages(self.version, include_focal=True):
            value = release_provenance.record_v2(self.dist, target, self.sha, self.version, "123",
                                                 variant=variant, compiler=f"rustc {artifact_catalog.toolchain()} (fixture)")
            (records / f"{target}-{variant}.json").write_text(json.dumps(value), encoding="utf-8")
        with patch.object(verify_candidate, "PUBLIC_KEY_PATH", public):
            verify_candidate.verify(self.dist, records, version=self.version, source_sha=self.sha, run_id="123")
            alias = next(values[-1] for values in aliases.values() if len(values) > 1)
            manifest["platforms"][alias]["signature"] = base64.b64encode(b"invalid signature").decode()
            manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
            with self.assertRaises(subprocess.CalledProcessError):
                verify_candidate.verify(self.dist, records, version=self.version, source_sha=self.sha, run_id="123")

    def test_github_publish_is_retryable_and_requires_the_staged_assets_and_tag(self):
        self.info["assets"] = [{"name": p.name} for p in self.dist.iterdir()]

        def publish(*args):
            self.info["isDraft"] = False

        def api(path, *args):
            return "v2.1.0" if path == "releases/latest" else "v2.0.0\tfalse"

        with (patch.object(release_channel, "api", side_effect=api),
              patch.object(release_channel, "release", return_value=self.info),
              patch.object(release_channel, "tag_sha", return_value=self.sha) as tag_sha,
              patch.object(release_channel, "gh", side_effect=publish) as gh):
            with self.assertRaisesRegex(ValueError, "tag changed"):
                release_channel.commit(self.dist, self.version, "b" * 40)
            missing = self.info["assets"].pop()
            with self.assertRaisesRegex(ValueError, "assets changed"):
                release_channel.commit(self.dist, self.version, self.sha)
            self.info["assets"].append(missing)
            gh.assert_not_called()
            release_channel.commit(self.dist, self.version, self.sha)
            release_channel.commit(self.dist, self.version, self.sha)
            gh.assert_called_once_with("release", "edit", "v2.1.0", "--draft=false",
                                       "--prerelease=false", "--latest=true")
            tag_sha.assert_called_with("v2.1.0")

    def test_release_progression_ignores_snapshots_and_isolates_preview_from_stable(self):
        published = "continuous-build\ttrue\nv0.4.0-beta.10\ttrue\nv0.3.0\tfalse"
        with patch.object(release_channel, "api", return_value=published):
            release_channel.check_progression("0.3.1")
            release_channel.check_progression("0.4.0-rc.1")
            for version in ("0.2.9", "0.3.0+build.1", "0.4.0-beta.2"):
                with self.subTest(version=version), self.assertRaisesRegex(ValueError, "older or equivalent"):
                    release_channel.check_progression(version)

    def test_v2_rejects_changed_build_identity_and_requires_every_variant(self):
        records = self.root / "records"
        records.mkdir()
        for target, variant in artifact_catalog.packages(self.version, include_focal=True):
            value = release_provenance.record_v2(self.dist, target, self.sha, self.version, "123",
                                                 variant=variant, compiler=f"rustc {artifact_catalog.toolchain()} (fixture)")
            (records / f"{target}-{variant}.json").write_text(json.dumps(value), encoding="utf-8")
        release_provenance.verify_v2(self.dist, records, self.sha, self.version, "123")
        path = records / "aarch64-unknown-linux-gnu-glibc231.json"
        original = path.read_text()
        for field in ("variant", "artifact_version", "compiler", "lockfile_sha256", "build_config_sha256", "source_sha", "run_id"):
            value = json.loads(original)
            value[field] = "wrong"
            path.write_text(json.dumps(value))
            with self.subTest(field=field), self.assertRaises(ValueError):
                release_provenance.verify_v2(self.dist, records, self.sha, self.version, "123")
        path.unlink()
        with self.assertRaisesRegex(ValueError, "incomplete v2"):
            release_provenance.verify_v2(self.dist, records, self.sha, self.version, "123")

    def test_repaired_packages_require_the_correct_run_and_focal_config(self):
        records = self.root / "records"
        records.mkdir()
        checkout = self.root / "checkout"
        gate = checkout / "scripts/compat/linux-focal/package.py"
        gate.parent.mkdir(parents=True)
        for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "scripts/compat/linux-focal/Dockerfile"):
            shutil.copyfile(artifact_catalog.ROOT / name, checkout / name)
        gate.write_text("original")
        plan = {"source_run_id": "123", "repair_run_id": "456",
                "rebuilt": ["macos-x64", "linux-arm64-glibc231"]}
        for target, variant in artifact_catalog.packages(self.version, include_focal=True):
            focal = (target, variant) == ("aarch64-unknown-linux-gnu", "glibc231")
            rebuilt = focal or target == "x86_64-apple-darwin"
            gate.write_text("patched" if focal else "original")
            value = release_provenance.record_v2(
                self.dist, target, self.sha, self.version, "456" if rebuilt else "123",
                variant=variant, compiler=f"rustc {artifact_catalog.toolchain()} (fixture)", root=checkout)
            (records / f"{target}-{variant}.json").write_text(json.dumps(value))
        gate.write_text("original")

        def verify(repair):
            release_provenance.verify_v2(self.dist, records, self.sha, self.version, "456",
                                         root=checkout, repair=repair)

        with self.assertRaisesRegex(ValueError, "mismatch"):
            verify(plan)
        with patch("release_recovery.repair_focal_gate", side_effect=lambda path: path.write_text("patched")):
            verify(plan)
            for changes in ({"source_run_id": "124"}, {"repair_run_id": "457"},
                            {"rebuilt": ["linux-arm64-glibc231"]}, {"rebuilt": ["linux-arm64"]}):
                with self.subTest(changes=changes), self.assertRaises(ValueError):
                    verify(plan | changes)
            self.assertEqual(gate.read_text(), "original")

    def test_contract_hash_is_independent_of_checkout_line_endings(self):
        path = self.root / "contract"
        path.write_bytes(b"first\r\nsecond\r\n")
        crlf = artifact_catalog.text_sha256(path)
        path.write_bytes(b"first\nsecond\n")
        self.assertEqual(crlf, artifact_catalog.text_sha256(path))


class ReceiptTests(unittest.TestCase):
    def test_structured_and_legacy_receipts_support_independent_idempotent_distribution(self):
        for structured in (True, False):
            with self.subTest(structured=structured):
                receipt = {"schema_version": 1, "tag": "v2.1.0", "version": "2.1.0", "source_sha": "a" * 40,
                           "channel": "stable", "run_id": "123", "sha256sums_sha256": hashlib.sha256(b"checksums").hexdigest()}
                def api(path, *args):
                    if path == "actions/runs/123":
                        return '{"workflow_id":5,"status":"completed","conclusion":"success"}'
                    if path == "actions/workflows/release.yml":
                        return '{"id":5}'
                    return "published-release\n" if structured else "published-release-tag\n"
                def gh(*args):
                    out = Path(args[args.index("--dir") + 1])
                    if args[0] == "run":
                        if structured:
                            (out / "release-receipt.json").write_text(json.dumps(receipt))
                        else:
                            (out / "published-release-tag.txt").write_text("v2.1.0\n")
                    else:
                        (out / "SHA256SUMS").write_bytes(b"checksums")
                with patch.object(release_receipt, "api", side_effect=api), patch.object(release_receipt, "gh", side_effect=gh), \
                        patch.object(release_receipt, "tag_sha", return_value="a" * 40), \
                        patch.object(release_receipt, "release", return_value={"tagName": "v2.1.0", "isDraft": False, "isPrerelease": False}):
                    for channel in ("gitee", "nix"):
                        for _ in range(2):
                            self.assertEqual(release_receipt.resolve(channel, run_id="123")["tag"], "v2.1.0")
                    if structured:
                        receipt["source_sha"] = "b" * 40
                        with self.assertRaises(ValueError):
                            release_receipt.resolve("nix", run_id="123")

    def test_mismatched_receipt_identity_and_checksum_are_rejected(self):
        value = {"schema_version": 1, "tag": "v2.1.0", "version": "2.1.0", "source_sha": "a" * 40,
                 "channel": "stable", "run_id": "123", "sha256sums_sha256": "b" * 64}
        expected = dict(run_id="123", tag="v2.1.0", source_sha="a" * 40, checksum="b" * 64)
        release_receipt.validate_receipt(value, **expected)
        for key in value:
            wrong = {**value, key: "wrong"}
            with self.subTest(key=key), self.assertRaises(ValueError):
                release_receipt.validate_receipt(wrong, **expected)

    def test_rehearsal_has_no_downstream_release_and_wrong_workflow_is_rejected(self):
        run = {"workflow_id": 5, "status": "completed", "conclusion": "success"}
        with patch.object(release_receipt, "api", side_effect=(json.dumps(run), '{"id":5}', "release-candidate\n")):
            self.assertEqual(release_receipt.resolve("nix", run_id="123")["publish"], "false")
        run["workflow_id"] = 6
        with patch.object(release_receipt, "api", side_effect=(json.dumps(run), '{"id":5}')):
            with self.assertRaises(ValueError):
                release_receipt.resolve("nix", run_id="123")

    def test_manual_prerelease_only_reaches_gitee_and_draft_is_rejected(self):
        info = {"tagName": "v2.1.0-beta.1", "isDraft": False, "isPrerelease": True}
        with patch.object(release_receipt, "release", return_value=info), patch.object(release_receipt, "gh"):
            self.assertEqual(release_receipt.resolve("nix", version="2.1.0-beta.1")["publish"], "false")
            self.assertEqual(release_receipt.resolve("gitee", version="2.1.0-beta.1")["publish"], "true")
            info["isDraft"] = True
            with self.assertRaises(ValueError):
                release_receipt.resolve("gitee", version="2.1.0-beta.1")


class SnapshotTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.dist = self.root / "dist"
        self.dist.mkdir()
        self.recovery = self.root / "recovery"
        (self.dist / "first.zip").write_bytes(b"new-first")
        (self.dist / "second.zip").write_bytes(b"new-second")
        self.assets = {"first.zip": b"old-first", "second.zip": b"old-second", "obsolete.zip": b"old-extra"}
        self.old_assets = dict(self.assets)
        self.ref = {"object": {"sha": "a" * 40}}
        self.info = {"name": "Old snapshot", "body": "old notes", "isDraft": False, "isPrerelease": True}
        self.events = []
        self.fail_asset = None
        notes = patch.object(snapshot_release.release_notes, "snapshot", return_value="snapshot")
        notes.start()
        self.addCleanup(notes.stop)
        for name, value in (("api", self.api), ("gh", self.gh), ("release", self.view)):
            mock = patch.object(snapshot_release, name, side_effect=value)
            mock.start()
            self.addCleanup(mock.stop)

    def api(self, path, *args, **kwargs):
        if path == "releases/tags/continuous-build":
            return self.info
        if path == "git/ref/tags/continuous-build":
            return self.ref
        method = args[args.index("--method") + 1]
        if method in ("PATCH", "POST"):
            sha = next(arg[4:] for arg in args if arg.startswith("sha="))
            self.ref = {"object": {"sha": sha}}
            self.events.append("tag")
            return self.ref
        if method == "DELETE":
            self.ref = None
            return None
        raise AssertionError((path, args))

    def view(self, tag):
        return {**self.info, "assets": [{"name": name} for name in self.assets]}

    def gh(self, *args):
        operation = args[1]
        if operation == "download":
            out = Path(args[args.index("--dir") + 1])
            names = [args[args.index("--pattern") + 1]] if "--pattern" in args else list(self.assets)
            for name in names:
                (out / name).write_bytes(self.assets[name])
        elif operation == "upload":
            path = Path(args[3])
            if path.name == self.fail_asset:
                raise RuntimeError("injected snapshot upload failure")
            self.assets[path.name] = path.read_bytes()
            self.events.append("upload:" + path.name)
        elif operation == "delete-asset":
            self.assets.pop(args[3])
            self.events.append("delete:" + args[3])
        elif operation == "edit":
            self.info["body"] = Path(args[args.index("--notes-file") + 1]).read_text()
            if "--draft=false" in args:
                self.info["isDraft"] = False
            self.events.append("notes")
        elif operation == "create":
            self.info = {"name": "continuous-build", "body": "Uploading", "isDraft": True, "isPrerelease": True}
        elif operation == "delete":
            self.info = None
            self.assets = {}
        else:
            raise AssertionError(args)

    def test_partial_snapshot_upload_preserves_old_tag_and_can_restore_all_assets(self):
        snapshot_release.backup(self.dist, self.recovery, "b" * 40)
        self.fail_asset = "second.zip"
        with self.assertRaises(RuntimeError):
            snapshot_release.publish(self.dist, self.recovery)
        self.assertEqual(self.ref["object"]["sha"], "a" * 40)
        self.assertIn("obsolete.zip", self.assets)
        self.assertNotIn("tag", self.events)
        self.fail_asset = None
        snapshot_release.restore(self.recovery)
        self.assertEqual(self.assets, self.old_assets)
        self.assertEqual(self.info["body"], "old notes")

    def test_snapshot_moves_tag_after_all_uploads_and_cleans_obsolete_assets_last(self):
        snapshot_release.backup(self.dist, self.recovery, "b" * 40)
        snapshot_release.publish(self.dist, self.recovery)
        self.assertEqual(self.assets, {"first.zip": b"new-first", "second.zip": b"new-second"})
        self.assertLess(self.events.index("upload:second.zip"), self.events.index("tag"))
        self.assertLess(self.events.index("notes"), self.events.index("delete:obsolete.zip"))

    def test_restore_refuses_newer_snapshot_and_corrupt_backup_before_any_write(self):
        snapshot_release.backup(self.dist, self.recovery, "b" * 40)
        (self.recovery / "assets/second.zip").write_bytes(b"corrupt")
        with self.assertRaises(ValueError):
            snapshot_release.restore(self.recovery)
        self.assertEqual(self.events, [])

        self.ref = {"object": {"sha": "c" * 40}}
        with self.assertRaises(ValueError):
            snapshot_release.restore(self.recovery)
        self.assertEqual(self.events, [])

    def test_first_snapshot_is_recoverable_to_original_absence(self):
        self.info, self.ref, self.assets = None, None, {}
        snapshot_release.backup(self.dist, self.recovery, "b" * 40)
        snapshot_release.publish(self.dist, self.recovery)
        self.assertFalse(self.info["isDraft"])
        snapshot_release.restore(self.recovery)
        self.assertIsNone(self.info)
        self.assertIsNone(self.ref)
        self.assertEqual(self.assets, {})

    def test_snapshot_with_no_previous_assets_restores_without_download_error(self):
        self.assets = {}
        snapshot_release.backup(self.dist, self.recovery, "b" * 40)
        snapshot_release.publish(self.dist, self.recovery)
        snapshot_release.restore(self.recovery)
        self.assertEqual(self.assets, {})


if __name__ == "__main__":
    unittest.main()
