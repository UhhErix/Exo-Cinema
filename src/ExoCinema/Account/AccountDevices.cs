namespace ExoCinema.Account;

/// <summary>One signed-in device of the account, as the service lists it, with whether it is this PC.</summary>
internal sealed record SessionRow(string Device, long Created, long LastUsed, bool Current, bool ThisPc = false, string? Name = null);

/// <summary>
/// The PCs of the account (CLIENT.md 4.3). Each Exo app on this PC keeps its own device ID in its own folder, so one PC can
/// hold several sessions: here they are one PC and show as one "This PC" row. This PC is every device ID the Exo apps on it
/// keep, read from their folders; every other device is another PC.
/// </summary>
internal static class AccountDevices
{
    private static readonly string[] Apps = ["ExoLauncher", "ExoCinema", "ExoBrowser"];

    /// <summary>This PC's device IDs: this app's own, and the ones the other Exo apps keep in their folders.</summary>
    internal static HashSet<string> OfThisPc(string ownId, string? dataDir = null, string? localAppData = null)
    {
        var ids = new HashSet<string>(StringComparer.Ordinal);
        if (AccountDevice.IsValid(ownId)) ids.Add(ownId);
        if (AccountDevice.PcId() is { } pcId) ids.Add(pcId);
        if (AccountDevice.ReadLegacyId(dataDir) is { } ownLegacy) ids.Add(ownLegacy);
        var local = localAppData ?? Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        if (!string.IsNullOrWhiteSpace(local))
        {
            foreach (var app in Apps)
            {
                if (AccountDevice.ReadLegacyId(Path.Combine(local, app)) is { } saved)
                    ids.Add(saved);
            }
        }
        return ids;
    }

    /// <summary>
    /// The service's session rows (CLIENT.md 3, GET /v1/sessions), oldest first. A row without a valid device ID is dropped:
    /// it can't be removed or named, so it isn't shown.
    /// </summary>
    internal static List<SessionRow> Parse(IEnumerable<System.Text.Json.Nodes.JsonNode?> rows)
    {
        var found = new List<SessionRow>();
        foreach (var row in rows)
        {
            if (row is not System.Text.Json.Nodes.JsonObject item) continue;
            var device = (string?)item["device"] ?? "";
            if (!AccountDevice.IsValid(device)) continue;
            var name = (string?)item["name"];
            found.Add(new SessionRow(device, (long?)item["created"] ?? 0, (long?)item["lastUsed"] ?? 0, (bool?)item["current"] ?? false, Name: string.IsNullOrWhiteSpace(name) ? null : name));
        }
        return found;
    }

    /// <summary>
    /// The rows with this PC's sessions merged into one, first; the other PCs follow in the service's order. A session is
    /// this PC's when it is the current one or its device is one of <paramref name="mine"/>.
    /// </summary>
    internal static IReadOnlyList<SessionRow> Merge(IReadOnlyList<SessionRow> rows, IReadOnlySet<string> mine)
    {
        bool Here(SessionRow row) => row.Current || mine.Contains(row.Device);
        var here = rows.Where(Here).ToList();
        var others = MergeByDevice(rows.Where(row => !Here(row)));
        if (here.Count == 0) return others;
        return [Combine(here, thisPc: true), .. others];
    }

    internal static IReadOnlyList<SessionRow> Merge(
        IReadOnlyList<SessionRow> rows,
        string ownId,
        IReadOnlySet<string>? thisPcIds = null) =>
        Merge(rows, thisPcIds ?? OfThisPc(ownId));

    private static List<SessionRow> MergeByDevice(IEnumerable<SessionRow> rows)
    {
        var groups = new Dictionary<string, List<SessionRow>>(StringComparer.Ordinal);
        var order = new List<string>();
        foreach (var row in rows)
        {
            if (!groups.TryGetValue(row.Device, out var list))
            {
                list = [];
                groups[row.Device] = list;
                order.Add(row.Device);
            }
            list.Add(row);
        }
        return order.Select(device => Combine(groups[device], thisPc: false)).ToList();
    }

    private static SessionRow Combine(List<SessionRow> group, bool thisPc)
    {
        var newestFirst = group
            .OrderByDescending(row => row.LastUsed)
            .ThenByDescending(row => row.Created)
            .ToList();
        var latest = newestFirst[0];
        var name = newestFirst.Select(row => row.Name).FirstOrDefault(n => !string.IsNullOrWhiteSpace(n));
        return new SessionRow(
            latest.Device,
            group.Min(row => row.Created),
            group.Max(row => row.LastUsed),
            group.Any(row => row.Current),
            ThisPc: thisPc,
            Name: name);
    }
}
