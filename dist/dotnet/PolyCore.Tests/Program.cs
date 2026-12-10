#nullable enable

using System;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Text.Json.Nodes;
using PolyCore;

namespace PolyCore.Tests;

internal static class Program
{
    private static int Main()
    {
        var bin = Environment.GetEnvironmentVariable("POLY_CORE_BIN");
        if (string.IsNullOrEmpty(bin))
        {
            Console.Error.WriteLine("POLY_CORE_BIN must be set");
            return 1;
        }

        var repoRoot = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "..", "..", "..", "..", ".."));
        var inputDir = Path.Combine(repoRoot, "vectors", "input");
        var expectedDir = Path.Combine(repoRoot, "vectors", "expected");
        var files = Directory.GetFiles(inputDir, "*.json").OrderBy(f => f, StringComparer.Ordinal).ToArray();
        if (files.Length == 0)
        {
            Console.Error.WriteLine($"no parity vectors found in {inputDir}");
            return 1;
        }

        foreach (var inputPath in files)
        {
            var name = Path.GetFileName(inputPath);
            using var inDoc = JsonDocument.Parse(File.ReadAllText(inputPath));
            var port = inDoc.RootElement.GetProperty("port").GetString()!;
            var inputJson = inDoc.RootElement.GetProperty("input").GetRawText();

            var expNode = JsonNode.Parse(File.ReadAllText(Path.Combine(expectedDir, name)))!;
            JsonNode actualNode;
            try
            {
                var outJson = VectorsDispatch.Dispatch(port, inputJson, bin);
                actualNode = new JsonObject
                {
                    ["status"] = "ok",
                    ["value"] = JsonNode.Parse(outJson),
                };
            }
            catch (PolyCoreException ex)
            {
                actualNode = new JsonObject
                {
                    ["status"] = "err",
                    ["error"] = new JsonObject
                    {
                        ["code"] = ex.Code,
                        ["message"] = ex.Message,
                    },
                };
            }

            if (!JsonNode.DeepEquals(actualNode, expNode))
            {
                Console.Error.WriteLine($"  ✗ dotnet {name}");
                Console.Error.WriteLine($"    expected: {expNode.ToJsonString()}");
                Console.Error.WriteLine($"    actual:   {actualNode.ToJsonString()}");
                return 1;
            }
            Console.WriteLine($"  ✓ dotnet {name}");
        }

        return 0;
    }
}
