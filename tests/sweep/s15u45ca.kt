// Exceptions in a file-processing pipeline: a custom hierarchy with a sealed base, try/catch/finally with
// nested finally blocks whose order is printed, rethrow, runCatching-free error mapping, and a retry loop.
sealed class PipelineError(message: String) : Exception(message) {
    class Missing(val path: String) : PipelineError("missing $path")
    class Corrupt(val path: String, val offset: Int) : PipelineError("corrupt $path at $offset")
    class Quota(val used: Int) : PipelineError("quota exceeded at $used")
}

class Pipeline(private val files: Map<String, String>, private val quota: Int) {
    var used = 0
        private set
    val events = mutableListOf<String>()

    fun read(path: String): String {
        events.add("open $path")
        try {
            val body = files[path] ?: throw PipelineError.Missing(path)
            val bad = body.indexOf('\u0000')
            if (bad >= 0) throw PipelineError.Corrupt(path, bad)
            used += body.length
            if (used > quota) throw PipelineError.Quota(used)
            return body
        } finally {
            events.add("close $path")
        }
    }

    fun readAll(paths: List<String>): Map<String, Int> {
        val sizes = LinkedHashMap<String, Int>()
        for (p in paths) {
            try {
                sizes[p] = read(p).length
            } catch (e: PipelineError.Missing) {
                sizes[p] = -1
                events.add("skip ${e.path}")
            } catch (e: PipelineError.Corrupt) {
                sizes[p] = -2
                events.add("repair? ${e.offset}")
            } finally {
                events.add("next")
            }
        }
        return sizes
    }

    fun retry(path: String, attempts: Int): String {
        var last: PipelineError? = null
        for (i in 1..attempts) {
            try {
                return read(path)
            } catch (e: PipelineError) {
                last = e
                events.add("attempt $i failed")
            }
        }
        throw last ?: IllegalStateException("no attempts")
    }
}

fun nested(): String {
    val trail = StringBuilder()
    try {
        try {
            trail.append("a")
            throw IllegalStateException("inner")
        } finally {
            trail.append("b")
        }
    } catch (e: IllegalStateException) {
        trail.append("c:${e.message}")
    } finally {
        trail.append("d")
    }
    return trail.toString()
}

fun main() {
    val files = mapOf(
        "a.txt" to "alpha",
        "b.txt" to "be\u0000ta",
        "c.txt" to "gamma-ray",
        "d.txt" to "delta",
    )
    val p = Pipeline(files, quota = 20)
    println(p.readAll(listOf("a.txt", "zz.txt", "b.txt", "c.txt", "d.txt")))
    println("used=${p.used}")
    println(p.events.size)
    p.events.forEach { println(it) }
    try {
        p.read("d.txt")
    } catch (e: PipelineError.Quota) {
        println("${e.message} / ${e.used}")
    }
    println(nested())
    val q = Pipeline(mapOf("x" to "xy"), quota = 100)
    try {
        println(q.retry("nope", 3))
    } catch (e: PipelineError) {
        println("gave up: ${e.message}")
    }
    println(q.events.count { it == "attempt 3 failed" })
    println(q.retry("x", 2))
    println(q.used)
    val err: PipelineError = PipelineError.Corrupt("w", 4)
    println(err is Exception)
    println(err.message)
}
