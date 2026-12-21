using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization.Metadata;

namespace ExoCinema;

internal static class AtomicFile
{
    private static readonly UTF8Encoding Utf8NoBom = new(encoderShouldEmitUTF8Identifier: false);

    internal static void WriteAllText(
        string path,
        string content,
        Encoding? encoding = null,
        bool flushToDisk = false,
        string? backupPath = null,
        Action<string>? beforePromote = null,
        bool preserveMetadata = false)
    {
        var enc = encoding ?? Utf8NoBom;
        Write(path, stream =>
        {
            using var writer = new StreamWriter(stream, enc, bufferSize: 4096, leaveOpen: true);
            writer.Write(content);
            writer.Flush();
        }, flushToDisk, backupPath, beforePromote, preserveMetadata);
    }

    internal static void WriteAllBytes(
        string path,
        ReadOnlySpan<byte> bytes,
        bool flushToDisk = false,
        string? backupPath = null,
        Action<string>? beforePromote = null,
        bool preserveMetadata = false)
    {
        var temp = CreateTempPath(path);
        var promoted = false;
        try
        {
            EnsureParentDirectory(path);
            using (var stream = new FileStream(temp, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            {
                stream.Write(bytes);
                if (flushToDisk) stream.Flush(flushToDisk: true);
            }
            beforePromote?.Invoke(temp);
            Promote(temp, path, backupPath, preserveMetadata);
            promoted = true;
        }
        finally
        {
            if (!promoted) TryDeleteTemp(temp);
        }
    }

    internal static async Task WriteAllBytesAsync(
        string path,
        ReadOnlyMemory<byte> bytes,
        CancellationToken cancellationToken = default,
        bool flushToDisk = false,
        string? backupPath = null,
        Action<string>? beforePromote = null,
        bool preserveMetadata = false)
    {
        var temp = CreateTempPath(path);
        var promoted = false;
        try
        {
            EnsureParentDirectory(path);
            using (var stream = new FileStream(temp, FileMode.CreateNew, FileAccess.Write, FileShare.None, bufferSize: 4096, useAsync: true))
            {
                await stream.WriteAsync(bytes, cancellationToken).ConfigureAwait(false);
                if (flushToDisk) stream.Flush(flushToDisk: true);
            }
            beforePromote?.Invoke(temp);
            Promote(temp, path, backupPath, preserveMetadata);
            promoted = true;
        }
        finally
        {
            if (!promoted) TryDeleteTemp(temp);
        }
    }

    internal static async Task WriteAllTextAsync(
        string path,
        string content,
        CancellationToken cancellationToken = default,
        Encoding? encoding = null,
        bool flushToDisk = false,
        string? backupPath = null,
        bool preserveMetadata = false)
    {
        var enc = encoding ?? Utf8NoBom;
        var temp = CreateTempPath(path);
        var promoted = false;
        try
        {
            EnsureParentDirectory(path);
            using (var stream = new FileStream(temp, FileMode.CreateNew, FileAccess.Write, FileShare.None, bufferSize: 4096, useAsync: true))
            {
                await using (var writer = new StreamWriter(stream, enc, bufferSize: 4096, leaveOpen: true))
                {
                    await writer.WriteAsync(content.AsMemory(), cancellationToken).ConfigureAwait(false);
                    await writer.FlushAsync(cancellationToken).ConfigureAwait(false);
                }
                if (flushToDisk) stream.Flush(flushToDisk: true);
            }
            Promote(temp, path, backupPath, preserveMetadata);
            promoted = true;
        }
        finally
        {
            if (!promoted) TryDeleteTemp(temp);
        }
    }

    internal static void Write(
        string path,
        Action<Stream> write,
        bool flushToDisk = false,
        string? backupPath = null,
        Action<string>? beforePromote = null,
        bool preserveMetadata = false)
    {
        var temp = CreateTempPath(path);
        var promoted = false;
        try
        {
            EnsureParentDirectory(path);
            using (var stream = new FileStream(temp, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            {
                write(stream);
                if (flushToDisk) stream.Flush(flushToDisk: true);
            }
            beforePromote?.Invoke(temp);
            Promote(temp, path, backupPath, preserveMetadata);
            promoted = true;
        }
        finally
        {
            if (!promoted) TryDeleteTemp(temp);
        }
    }

    internal static void WriteJson<T>(
        string path,
        T value,
        JsonSerializerOptions? options = null,
        bool flushToDisk = false,
        string? backupPath = null) =>
        Write(path, stream => JsonSerializer.Serialize(stream, value, options), flushToDisk, backupPath);

    internal static void WriteJson<T>(
        string path,
        T value,
        JsonTypeInfo<T> typeInfo,
        bool flushToDisk = false,
        string? backupPath = null) =>
        Write(path, stream => JsonSerializer.Serialize(stream, value, typeInfo), flushToDisk, backupPath);

    private static string CreateTempPath(string path) =>
        $"{path}.{Environment.ProcessId}.{Guid.NewGuid():N}.tmp";

    private static void EnsureParentDirectory(string path)
    {
        if (Path.GetDirectoryName(path) is { Length: > 0 } dir)
            Directory.CreateDirectory(dir);
    }

    private static void Promote(string tempPath, string targetPath, string? backupPath, bool preserveMetadata)
    {
        if ((backupPath is not null || preserveMetadata) && File.Exists(targetPath))
        {
            try
            {
                File.Replace(tempPath, targetPath, backupPath, ignoreMetadataErrors: true);
                return;
            }
            catch (Exception ex) when (ex is IOException or PlatformNotSupportedException && File.Exists(tempPath))
            {
                if (backupPath is not null)
                    File.Copy(targetPath, backupPath, overwrite: true);
                if (preserveMetadata)
                {
                    try
                    {
                        File.Move(tempPath, targetPath, overwrite: true);
                        return;
                    }
                    catch (IOException) when (File.Exists(tempPath) && !new FileInfo(targetPath).IsReadOnly)
                    {
                        File.Copy(tempPath, targetPath, overwrite: true);
                        TryDeleteTemp(tempPath);
                        return;
                    }
                }
            }
        }

        File.Move(tempPath, targetPath, overwrite: true);
    }

    private static void TryDeleteTemp(string tempPath)
    {
        try
        {
            if (File.Exists(tempPath)) File.Delete(tempPath);
        }
        catch { }
    }
}
