// Run check: the bar for rmt's output is that it loads, passes the JVM verifier and runs like
// kotlinc's build of the same sources (byte equality is reported, not required; CLAUDE.md, "The bar").
//
// usage: java scripts/runcheck/RunCheck.java <classpath> <jobs-file>
//   <classpath>  the stdlib (and anything else every job needs), `:`-separated
//   <jobs-file>  one job per line: name TAB kotlinc-classes-dir TAB rmt-classes-dir [TAB extra-classpath]
//
// For each job and each side, every class is loaded and linked (`getDeclaredMethods` links the
// class, and linking runs the verifier), then every `public static void main(String[])` runs in
// class-name order with its output captured. A job is `ok-run` when rmt's side has no linkage error
// that kotlinc's side lacks and every `main` prints the same (after hash codes and lambda class
// names are masked), else `BAD` with the first difference. One line per job on stdout.
import java.io.*;
import java.lang.reflect.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.regex.Pattern;
import java.util.stream.*;

public class RunCheck {
    static final long TIMEOUT_MS = Long.getLong("runcheck.timeout", 10_000);
    static final Pattern HASH = Pattern.compile("@[0-9a-f]{4,}\\b");
    static final Pattern LAMBDA = Pattern.compile("\\$\\$Lambda[^\\s,)\\]}]*");
    static final Pattern KT_LAMBDA = Pattern.compile("\\$[A-Za-z0-9_]*\\$[0-9]+(\\$[0-9]+)*");

    record Side(Map<String, String> linkErrors, Map<String, String> mains) {}

    public static void main(String[] args) throws Exception {
        URL[] base = Arrays.stream(args[0].split(":")).filter(s -> !s.isEmpty()).map(RunCheck::url).toArray(URL[]::new);
        ClassLoader parent = new URLClassLoader(base, ClassLoader.getPlatformClassLoader());
        PrintStream out = System.out;
        System.setIn(new ByteArrayInputStream(new byte[0]));
        for (String line : Files.readAllLines(Path.of(args[1]))) {
            if (line.isBlank()) continue;
            String[] f = line.split("\t");
            String name = f[0];
            ClassLoader jobParent = parent;
            if (f.length > 3 && !f[3].isEmpty()) {
                URL[] extra = Arrays.stream(f[3].split(":")).filter(s -> !s.isEmpty()).map(RunCheck::url).toArray(URL[]::new);
                jobParent = new URLClassLoader(extra, parent);
            }
            String verdict;
            try {
                Side k = side(Path.of(f[1]), jobParent);
                Side r = side(Path.of(f[2]), jobParent);
                verdict = compare(k, r);
            } catch (Throwable t) {
                verdict = "BAD: run check failed: " + t;
            } finally {
                System.setOut(out);
                System.setErr(out);
            }
            out.println(name + " " + verdict);
            out.flush();
        }
        System.exit(0);
    }

    static String compare(Side k, Side r) {
        for (var e : r.linkErrors.entrySet()) {
            String kErr = k.linkErrors.get(e.getKey());
            if (kErr == null || !kind(kErr).equals(kind(e.getValue()))) {
                return "BAD: " + e.getKey() + ": " + oneLine(e.getValue());
            }
        }
        if (!k.mains.keySet().equals(r.mains.keySet())) {
            return "BAD: main classes differ: kotlinc " + k.mains.keySet() + ", rmt " + r.mains.keySet();
        }
        for (var e : k.mains.entrySet()) {
            String kOut = mask(e.getValue()), rOut = mask(r.mains.get(e.getKey()));
            if (!kOut.equals(rOut)) {
                return "BAD: " + e.getKey() + ".main printed [" + clip(rOut) + "], kotlinc's [" + clip(kOut) + "]";
            }
        }
        return "ok-run";
    }

    static String kind(String err) {
        int i = err.indexOf(':');
        return i < 0 ? err : err.substring(0, i);
    }

    static String mask(String s) {
        s = HASH.matcher(s).replaceAll("@H");
        s = LAMBDA.matcher(s).replaceAll("\\$\\$Lambda");
        return KT_LAMBDA.matcher(s).replaceAll("\\$L");
    }

    static String clip(String s) {
        s = s.replace("\n", "|");
        return s.length() > 160 ? s.substring(0, 160) + "..." : s;
    }

    static String oneLine(String s) {
        return clip(s.replace("\r", ""));
    }

    static Side side(Path dir, ClassLoader parent) throws Exception {
        Map<String, String> linkErrors = new TreeMap<>();
        Map<String, String> mains = new TreeMap<>();
        List<String> names;
        try (Stream<Path> files = Files.walk(dir)) {
            names = files.filter(p -> p.toString().endsWith(".class"))
                    .map(p -> dir.relativize(p).toString())
                    .map(s -> s.substring(0, s.length() - ".class".length()).replace(File.separatorChar, '.'))
                    .filter(s -> !s.equals("module-info"))
                    .sorted().collect(Collectors.toList());
        }
        URLClassLoader loader = new URLClassLoader(new URL[] {dir.toUri().toURL()}, parent);
        List<Method> mainMethods = new ArrayList<>();
        for (String n : names) {
            try {
                Class<?> c = Class.forName(n, false, loader);
                for (Method m : c.getDeclaredMethods()) {
                    if (m.getName().equals("main") && Modifier.isStatic(m.getModifiers()) && Modifier.isPublic(m.getModifiers())
                            && m.getReturnType() == void.class && Arrays.equals(m.getParameterTypes(), new Class<?>[] {String[].class})) {
                        mainMethods.add(m);
                    }
                }
            } catch (LinkageError | ClassNotFoundException e) {
                linkErrors.put(n, e.getClass().getName() + ": " + e.getMessage());
            }
        }
        for (Method m : mainMethods) {
            mains.put(m.getDeclaringClass().getName(), run(m));
        }
        return new Side(linkErrors, mains);
    }

    static String run(Method m) throws Exception {
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        PrintStream capture = new PrintStream(buf, true, StandardCharsets.UTF_8);
        String[] result = new String[1];
        Thread t = new Thread(() -> {
            System.setOut(capture);
            System.setErr(capture);
            try {
                m.invoke(null, (Object) new String[0]);
                result[0] = "";
            } catch (InvocationTargetException e) {
                Throwable c = e.getCause();
                result[0] = "\nthrew " + c.getClass().getName() + ": " + c.getMessage();
            } catch (Throwable e) {
                result[0] = "\nthrew " + e.getClass().getName() + ": " + e.getMessage();
            }
        });
        t.setDaemon(true);
        t.start();
        t.join(TIMEOUT_MS);
        capture.flush();
        String printed = buf.toString(StandardCharsets.UTF_8);
        return printed + (t.isAlive() ? "\ntimeout" : result[0]);
    }

    static URL url(String s) {
        try {
            return Path.of(s).toUri().toURL();
        } catch (MalformedURLException e) {
            throw new UncheckedIOException(e);
        }
    }
}
