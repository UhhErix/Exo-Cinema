using System.Diagnostics;
using System.Text;
using System.Text.Json;
using ExoCinema.Account;
using ExoCinema.Mpv;
using ExoCinema.Updates;

namespace ExoCinema.Tests;

public sealed class PropertyInvariantTests : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "exo-cinema-prop-" + Guid.NewGuid().ToString("N"));

    public PropertyInvariantTests() => Directory.CreateDirectory(_root);

    public void Dispose()
    {
        FileUpdater.TryDelete(_root);
    }

    [Fact]
    public void CrashReport_property_never_exceeds_cap_or_fails_acceptance_on_adversarial_inputs()
    {
        var spec = new PropertySpec(
            "cinema-parity",
            "CrashReport",
            "scrub-and-cap-invariant",
            "CrashReport.Build always produces an Acceptable payload within MaxExcerpt with zero personal leaks");

        string[] secrets = ["https://media.example.invalid:8920", "tok-synth-99887766", "Secret Sample Title"];
        const string user = "SampleUser";
        const string profile = @"C:\Users\SampleUser";
        const string machine = "WORKSTATION-42";

        PropTest.ForAll(
            spec,
            trials: 180,
            seed: 0xC10E_0001UL,
            gen: rng =>
            {
                var lineCount = rng.RangeInt(1, 20);
                var lines = new string[lineCount];
                for (var i = 0; i < lineCount; i++)
                    lines[i] = rng.AdversarialString(160);
                return string.Join('\n', lines);
            },
            shrink: PropShrink.String,
            check: raw =>
            {
                var payload = CrashReport.Build("PlaybackFailed", raw, "1.6.0", "10.0.26100.0", user, profile, machine, secrets, "PlaybackFailed");
                if (payload.Excerpt.Length > CrashReport.MaxExcerpt)
                    return $"excerpt length {payload.Excerpt.Length} exceeded {CrashReport.MaxExcerpt}";
                if (!CrashReport.Acceptable(payload))
                    return $"payload rejected by Acceptable: {payload.Excerpt}";
                if (payload.Excerpt.Contains("media.example.invalid", StringComparison.OrdinalIgnoreCase))
                    return "leaked secret host";
                if (payload.Excerpt.Contains("tok-synth-99887766", StringComparison.OrdinalIgnoreCase))
                    return "leaked secret token";
                if (payload.Excerpt.Contains("Secret Sample Title", StringComparison.OrdinalIgnoreCase))
                    return "leaked secret title";
                return null;
            },
            edgeCases:
            [
                "",
                new string('a', CrashReport.MaxScrubInput + 5000),
                @"C:\Users\SampleUser\Videos\Secret Sample Title.mkv",
                "user@example.com https://media.example.invalid:8920/stream?x=1 /home/sampleuser/test",
                "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefghijklmnopqrstuvwx",
            ]);
    }

    [Fact]
    public void PlayStream_property_suits_and_mkv_index_never_throw_on_adversarial_inputs()
    {
        var urlSpec = new PropertySpec(
            "cinema-parity",
            "PlayStream",
            "url-suitability-invariant",
            "PlayStream.Suits accepts only absolute http(s) URLs without .m3u8 and never throws");

        PropTest.ForAll(
            urlSpec,
            trials: 250,
            seed: 0xC10E_0002UL,
            gen: rng => rng.AdversarialString(120),
            shrink: PropShrink.String,
            check: url =>
            {
                var ok = PlayStream.Suits(url);
                if (!ok) return null;
                if (!Uri.TryCreate(url, UriKind.Absolute, out var uri))
                    return "Suits returned true for non-absolute URI";
                if (uri.Scheme is not ("http" or "https"))
                    return $"Suits accepted non-http(s) scheme {uri.Scheme}";
                if (url.Contains(".m3u8", StringComparison.OrdinalIgnoreCase))
                    return "Suits accepted HLS .m3u8 URL";
                return null;
            },
            edgeCases:
            [
                "",
                "file:///C:/film.mkv",
                "ftp://files.example/a.mkv",
                "https://files.example/live/index.m3u8",
                "https://files.example/live/INDEX.M3U8?token=1",
                "https://files.example/film.mkv",
            ]);

        var mkvSpec = new PropertySpec(
            "cinema-parity",
            "PlayStream",
            "mkv-index-fuzz-safety",
            "MkvIndex.ReadHead and ReadCues never throw unhandled exceptions on arbitrary bytes");

        PropTest.ForAll(
            mkvSpec,
            trials: 250,
            seed: 0xC10E_0003UL,
            gen: rng =>
            {
                var tail = rng.Bytes(128);
                return rng.NextInt(3) switch
                {
                    0 => [0x1A, 0x45, 0xDF, 0xA3, .. tail],
                    1 => [0x1C, 0x53, 0xBB, 0x6B, .. tail],
                    _ => tail,
                };
            },
            shrink: PropShrink.Bytes,
            check: bytes =>
            {
                var header = MkvIndex.ReadHead(bytes);
                if (header is { } h)
                {
                    if (h.CuesAt < 0 || h.Scale <= 0)
                        return $"invalid header CuesAt={h.CuesAt} Scale={h.Scale}";
                }
                var index = MkvIndex.ReadCues(bytes, segmentStart: 0, scale: 1_000_000);
                if (index is not null)
                {
                    var (from, _) = index.For(0);
                    if (from < 0) return $"negative cue offset {from}";
                }
                return null;
            },
            edgeCases:
            [
                [0x1A, 0x45, 0xDF, 0xA3, 0xFF],
                [0x1C, 0x53, 0xBB, 0x6B, 0xFF, 0xBB, 0xFF, 0xB3, 0xFF],
            ]);
    }

    [Fact]
    public void Updates_property_SafePath_enforces_cx12_invariants_against_ads_traversal_and_reserved_names()
    {
        var spec = new PropertySpec(
            "cinema-parity",
            "Updates",
            "cx12-safe-relative-path",
            "PayloadManifest.SafePath rejects ADS colons, traversal, backslashes, control chars, and Windows reserved names");

        string[] reserved =
        [
            "CON", "PRN", "AUX", "NUL",
            "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
            "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
        ];

        PropTest.ForAll(
            spec,
            trials: 300,
            seed: 0xC10E_0004UL,
            gen: rng => rng.AdversarialString(80),
            shrink: PropShrink.String,
            check: candidate =>
            {
                if (!PayloadManifest.SafePath(candidate)) return null;
                if (candidate.Length == 0 || candidate.Length > 240) return "invalid length accepted";
                if (candidate.Contains('\\') || candidate.Contains(':') || candidate.StartsWith('/') || candidate.EndsWith('/'))
                    return "unsafe separator or colon accepted";
                foreach (var seg in candidate.Split('/'))
                {
                    if (seg.Length == 0 || seg is "." or ".." || seg.EndsWith('.') || seg.EndsWith(' '))
                        return $"unsafe segment accepted: '{seg}'";
                    if (seg.Any(c => c < 0x20 || char.IsControl(c)))
                        return "control character accepted";
                    var dot = seg.IndexOf('.');
                    var stem = (dot >= 0 ? seg[..dot] : seg).TrimEnd(' ').ToUpperInvariant();
                    if (reserved.Contains(stem))
                        return $"Windows reserved device name accepted: '{seg}'";
                }
                return null;
            },
            edgeCases:
            [
                "foo.dll:evil",
                "sub/app.exe:$DATA",
                "dir/CON .txt",
                "dir/NUL   .exe",
                "dir/com1.dll",
                "dir/LPT9",
                "dir/aux.json",
                "dir/a?b.txt",
                "dir/a\x01b.txt",
                "/leading.dll",
                "trailing/",
                "../escape.dll",
                "a\\b.dll",
                "bin/ExoCinema.exe",
            ]);

        Assert.False(PayloadManifest.SafePath("foo.dll:evil"));
        Assert.False(PayloadManifest.SafePath("sub/app.exe:$DATA"));
        Assert.False(PayloadManifest.SafePath("dir/CON .txt"));
        Assert.False(PayloadManifest.SafePath("dir/NUL   .exe"));
        Assert.False(PayloadManifest.SafePath("dir/com1.dll"));
        Assert.False(PayloadManifest.SafePath("dir/LPT9"));
        Assert.False(PayloadManifest.SafePath("dir/a?b.txt"));
        Assert.False(PayloadManifest.SafePath("dir/a\x01b.txt"));
        Assert.True(PayloadManifest.SafePath("wwwroot/index.html"));
        Assert.True(PayloadManifest.SafePath("ExoCinema.exe"));
    }

    [Fact]
    public void Updates_cx13_blocks_ntfs_junction_before_any_external_side_effect_and_safe_delete_never_follows_junction()
    {
        var staging = Directory.CreateDirectory(Path.Combine(_root, "cx13-stage")).FullName;
        var outside = Directory.CreateDirectory(Path.Combine(_root, "cx13-outside")).FullName;
        var sentinel = Path.Combine(outside, "keep.txt");
        File.WriteAllText(sentinel, "untouched");

        var junction = Path.Combine(staging, "escape");
        CreateJunction(junction, outside);

        var err = Assert.Throws<FileUpdateUnavailable>(() => FileUpdater.Place(staging, "escape/created_outside/payload.bin"));
        Assert.Equal("unsafe-path", err.Reason);
        Assert.False(Directory.Exists(Path.Combine(outside, "created_outside")));

        FileUpdater.SafeDeleteDirectory(staging);

        Assert.False(Directory.Exists(staging));
        Assert.True(File.Exists(sentinel));
        Assert.Equal("untouched", File.ReadAllText(sentinel));
    }

    [Fact]
    public void AccountDevices_property_merge_and_derive_pc_id_preserve_invariants()
    {
        var pcIdSpec = new PropertySpec(
            "cinema-parity",
            "AccountDevices",
            "deterministic-hmac-pcid",
            "AccountDevice.DerivePcId is deterministic, valid 32-char lower hex, and changes with either input");

        PropTest.ForAll(
            pcIdSpec,
            trials: 160,
            seed: 0xC10E_0005UL,
            gen: rng => (Guid: rng.AsciiString(36), Sid: rng.AsciiString(36)),
            shrink: PropShrink.None,
            check: pair =>
            {
                var a = AccountDevice.DerivePcId(pair.Guid, pair.Sid);
                var b = AccountDevice.DerivePcId($"  {pair.Guid}  ", $" {pair.Sid}\t");
                if (!AccountDevice.IsValid(a)) return $"invalid derived id: '{a}'";
                if (a != b) return $"not trim-invariant: '{a}' vs '{b}'";
                var other = AccountDevice.DerivePcId(pair.Guid + "X", pair.Sid);
                if (a == other) return "collision on MachineGuid mutation";
                return null;
            });

        var mergeSpec = new PropertySpec(
            "cinema-parity",
            "AccountDevices",
            "session-merge-deduplication",
            "AccountDevices.Merge places at most one ThisPc row first with min Created / max LastUsed and deduplicates other devices");

        string[] pool =
        [
            "11111111111111111111111111111111",
            "22222222222222222222222222222222",
            "33333333333333333333333333333333",
            "44444444444444444444444444444444",
            "55555555555555555555555555555555",
        ];

        PropTest.ForAll(
            mergeSpec,
            trials: 200,
            seed: 0xC10E_0006UL,
            gen: rng =>
            {
                var count = rng.RangeInt(0, 12);
                var rows = new SessionRow[count];
                for (var i = 0; i < count; i++)
                {
                    var created = rng.RangeLong(1, 5000);
                    var used = rng.RangeLong(created, 9000);
                    var dev = rng.Choose<string>(pool);
                    var name = rng.NextBool() ? $"PC-{rng.NextInt(10)}" : null;
                    rows[i] = new SessionRow(dev, created, used, rng.NextInt(5) == 0, Name: name);
                }
                return rows;
            },
            shrink: PropShrink.ArrayShrink,
            check: rows =>
            {
                var mine = new HashSet<string>(StringComparer.Ordinal) { pool[0], pool[1] };
                var merged = AccountDevices.Merge(rows, mine);
                var thisPcRows = merged.Where(r => r.ThisPc).ToList();
                var expectedHere = rows.Where(r => r.Current || mine.Contains(r.Device)).ToList();
                if (expectedHere.Count == 0)
                {
                    if (thisPcRows.Count != 0) return "unexpected ThisPc row when none belonged to this PC";
                }
                else
                {
                    if (thisPcRows.Count != 1) return $"expected 1 ThisPc row, got {thisPcRows.Count}";
                    if (!merged[0].ThisPc) return "ThisPc row must be first";
                    if (merged[0].Created != expectedHere.Min(r => r.Created)) return "ThisPc Created != min";
                    if (merged[0].LastUsed != expectedHere.Max(r => r.LastUsed)) return "ThisPc LastUsed != max";
                    if (merged[0].Current != expectedHere.Any(r => r.Current)) return "ThisPc Current mismatch";
                }
                var others = merged.Where(r => !r.ThisPc).ToList();
                if (others.Select(r => r.Device).Distinct(StringComparer.Ordinal).Count() != others.Count)
                    return "duplicate other-PC device rows after Merge";
                return null;
            });
    }

    [Fact]
    public void AtomicFile_property_round_trips_arbitrary_bytes_with_no_temp_leaks()
    {
        var spec = new PropertySpec(
            "cinema-parity",
            "AtomicFile",
            "atomic-write-roundtrip",
            "AtomicFile.WriteAllBytes writes exact content, creates parent dirs, and leaves zero *.tmp files");

        var dir = Path.Combine(_root, "atomic-prop");
        var target = Path.Combine(dir, "nested", "state.bin");

        PropTest.ForAll(
            spec,
            trials: 80,
            seed: 0xC10E_0007UL,
            gen: rng => rng.Bytes(2048),
            shrink: PropShrink.Bytes,
            check: bytes =>
            {
                AtomicFile.WriteAllBytes(target, bytes);
                var readBack = File.ReadAllBytes(target);
                if (!readBack.AsSpan().SequenceEqual(bytes))
                    return $"byte mismatch: wrote {bytes.Length}, read {readBack.Length}";
                var leftovers = Directory.GetFiles(Path.GetDirectoryName(target)!, "*.tmp");
                if (leftovers.Length != 0)
                    return $"leftover temp files: {string.Join(", ", leftovers)}";
                return null;
            });
    }

    [Fact]
    public async Task AtomicFile_supports_backup_rollback_metadata_encoding_and_concurrent_writers()
    {
        var ct = TestContext.Current.CancellationToken;
        var dir = Directory.CreateDirectory(Path.Combine(_root, "atomic-unit")).FullName;

        var keep = Path.Combine(dir, "keep.json");
        var backup = keep + ".bak";
        AtomicFile.WriteAllText(keep, "first");
        AtomicFile.WriteAllText(keep, "second", flushToDisk: true, backupPath: backup);
        Assert.Equal("second", File.ReadAllText(keep));
        Assert.Equal("first", File.ReadAllText(backup));

        Assert.Throws<InvalidOperationException>(() =>
            AtomicFile.Write(keep, stream =>
            {
                stream.Write("partial"u8);
                throw new InvalidOperationException("boom");
            }));
        Assert.Equal("second", File.ReadAllText(keep));

        var jsonPath = Path.Combine(dir, "obj.json");
        AtomicFile.WriteJson(jsonPath, new Dictionary<string, int> { ["k"] = 7 }, flushToDisk: true);
        var parsed = JsonSerializer.Deserialize<Dictionary<string, int>>(File.ReadAllText(jsonPath));
        Assert.Equal(7, parsed!["k"]);

        var syncPath = Path.Combine(dir, "utf8-sync.txt");
        var asyncPath = Path.Combine(dir, "utf8-async.txt");
        const string sample = "Exo café — 日本語";
        AtomicFile.WriteAllText(syncPath, sample);
        await AtomicFile.WriteAllTextAsync(asyncPath, sample, cancellationToken: ct);
        Assert.Equal(File.ReadAllBytes(syncPath), File.ReadAllBytes(asyncPath));
        Assert.NotEqual(0xEF, File.ReadAllBytes(asyncPath)[0]);

        var metaPath = Path.Combine(dir, "meta.txt");
        AtomicFile.WriteAllText(metaPath, "initial");
        var created = new DateTime(2024, 5, 6, 7, 8, 9, DateTimeKind.Utc);
        File.SetCreationTimeUtc(metaPath, created);
        AtomicFile.WriteAllBytes(metaPath, Encoding.UTF8.GetBytes("updated"), preserveMetadata: true);
        Assert.Equal("updated", File.ReadAllText(metaPath));
        Assert.Equal(created, File.GetCreationTimeUtc(metaPath));

        var concurrent = Path.Combine(dir, "concurrent.bin");
        var tasks = Enumerable.Range(0, 12).Select(i => Task.Run(async () =>
        {
            for (var j = 0; j < 4; j++)
            {
                try { await AtomicFile.WriteAllBytesAsync(concurrent, Encoding.UTF8.GetBytes($"w-{i}-{j}"), ct); }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
            }
        }, ct)).ToArray();
        await Task.WhenAll(tasks);

        Assert.True(File.Exists(concurrent));
        Assert.StartsWith("w-", File.ReadAllText(concurrent));
        Assert.Empty(Directory.GetFiles(dir, "*.tmp"));
    }

    private static void CreateJunction(string linkPath, string targetPath)
    {
        var start = new ProcessStartInfo("cmd.exe")
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
        };
        start.ArgumentList.Add("/C");
        start.ArgumentList.Add("mklink");
        start.ArgumentList.Add("/J");
        start.ArgumentList.Add(linkPath);
        start.ArgumentList.Add(targetPath);
        using var proc = Process.Start(start)!;
        Assert.True(proc.WaitForExit(15_000));
        Assert.Equal(0, proc.ExitCode);
    }
}
