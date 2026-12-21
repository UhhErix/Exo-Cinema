using System.Text.Json.Nodes;

namespace ExoCinema.Jellyfin;

/// <summary>A title's versions on the server (its MediaSources), best for this PC first: what the source sheet and Play pick.</summary>
internal static class SourceRank
{
    /// <summary>
    /// Best first, for this PC: with the link's measured speed, a version whose bitrate fits it (LinkFit) before one that
    /// would stop to buffer; then the most detailed picture this PC is built for (above
    /// 1080p only on a dedicated graphics card that decodes it itself: PictureRules.HeightCap); then one the card decodes;
    /// then the highest bitrate. Only an order: a version is played as it is, never transcoded.
    /// </summary>
    public static IEnumerable<JsonNode> Rank(List<JsonNode> sources, GraphicsCard card, double? linkMbps)
    {
        return sources
            .Select(s =>
            {
                var video = (s["MediaStreams"] as JsonArray)?.FirstOrDefault(m => (string?)m?["Type"] == "Video");
                var codec = (string?)video?["Codec"];
                // HDR is 10-bit whether the bit depth is given or not.
                var tenBit = ((int?)video?["BitDepth"] ?? 8) >= 10 || (string?)video?["VideoRange"] == "HDR";
                // The server's average bitrate for the version, in Mb/s (Jellyfin writes it in bits a second).
                var bits = (long?)s["Bitrate"] ?? 0;
                var mbps = bits > 0 ? bits / 1e6 : (double?)null;
                var h = (int?)video?["Height"] ?? 0;
                var heightScore = h <= PictureRules.HeightCap(card, codec, tenBit) ? h : -h;
                return (Source: s, Fits: LinkFit.Fits(mbps, linkMbps), HeightScore: heightScore, Decodes: card.Decodes(codec, tenBit), Bits: bits);
            })
            .OrderByDescending(x => x.Fits)
            .ThenByDescending(x => x.HeightScore)
            .ThenByDescending(x => x.Decodes)
            .ThenByDescending(x => x.Bits)
            .Select(x => x.Source);
    }
}
