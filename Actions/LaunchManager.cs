using System.Diagnostics;
using MulderConfig.Configuration;
using MulderConfig.Logic;
using MulderConfig.Apply;
using System.Runtime.CompilerServices;

[assembly: InternalsVisibleTo("MulderConfigTests")]

namespace MulderConfig.Actions;

public class LaunchManager(ConfigModel config, string title, IReadOnlyDictionary<string, object?> choices)
{
    public void Launch()
    {
        var (exePath, workDir, wait, args) = ResolveLaunch();

        if (!File.Exists(exePath))
        {
            throw new FileNotFoundException("Can't find executable.", exePath);
        }

        Process process = new()
        {
            StartInfo = new ProcessStartInfo
            {
                FileName = exePath,
                WorkingDirectory = workDir,
                Arguments = args,
                UseShellExecute = false
            }
        };
        process.Start();

        if (wait)
        {
            process.WaitForExit();
        }
    }

    internal (string exePath, string workDir, bool wait, string args) ResolveLaunch()
    {
        var selected = new Dictionary<string, object?>(choices, StringComparer.OrdinalIgnoreCase)
        {
            ["Title"] = title
        };

        // Defaults
        var exePath = MakePath(config.Game.OriginalExe);
        var workDir = Application.StartupPath;
        bool wait = false;
        var args = new List<string>();

        foreach (var rule in config.Actions.Launch)
        {
            if (rule.When != null && !WhenResolver.Match(rule.When, selected))
                continue;

            // Atomic override: last match wins
            if (rule.Exec != null)
            {
                exePath = MakePath(rule.Exec.Name);
                workDir = MakePath(rule.Exec.WorkDir);
                wait = rule.Exec.Wait ?? false;
            }

            // Cumulative: append all matching args
            if (rule.Args != null)
            {
                foreach (var a in rule.Args)
                {
                    if (!string.IsNullOrWhiteSpace(a))
                        args.Add(a);
                }
            }
        }

        return (exePath, workDir, wait, string.Join(" ", args));
    }

    private static string MakePath(string path)
    {
        if (Path.IsPathRooted(path))
            return Path.GetFullPath(path);

        return Path.GetFullPath(Path.Combine(Application.StartupPath, path));
    }
}
