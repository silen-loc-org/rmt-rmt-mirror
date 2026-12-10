// Typealiases over generic maps, a Result pipeline and a lazily computed configuration.
import java.util.TreeMap

typealias Env = Map<String, String>
typealias Parser<T> = (String) -> Result<T>

class Config(private val env: Env) {
    val port: Int by lazy {
        println("computing port")
        env["PORT"]?.toIntOrNull() ?: 8080
    }

    val host: String by lazy { env["HOST"] ?: "localhost" }

    fun describe(): String = "$host:$port"
}

val intParser: Parser<Int> = { s ->
    s.trim().toIntOrNull()?.let { Result.success(it) }
        ?: Result.failure(IllegalArgumentException("not an int: '$s'"))
}

val boolParser: Parser<Boolean> = { s ->
    when (s.lowercase()) {
        "yes", "true" -> Result.success(true)
        "no", "false" -> Result.success(false)
        else -> Result.failure(IllegalArgumentException("not a bool: '$s'"))
    }
}

fun <T> Parser<T>.orDefault(fallback: T): Parser<T> = { s ->
    this(s).recoverCatching { fallback }
}

fun parseLine(line: String): Pair<String, String>? {
    val idx = line.indexOf('=')
    if (idx <= 0) return null
    return line.substring(0, idx).trim() to line.substring(idx + 1).trim()
}

fun loadEnv(lines: List<String>): TreeMap<String, String> {
    val out = TreeMap<String, String>()
    lines.mapNotNull { parseLine(it) }.forEach { (k, v) -> out[k] = v }
    return out
}

fun main() {
    val lines = listOf("PORT = 9000", "HOST=example.org", "bad line", "=oops", "DEBUG= yes")
    val env: Env = loadEnv(lines)
    println(env)

    val cfg = Config(env)
    println("before: host=${cfg.host}")
    println(cfg.describe())
    println(cfg.describe())

    val portResult = intParser(env["PORT"] ?: "")
    println(portResult.getOrNull())
    val tries = listOf("42", " 7 ", "seven")
    for (t in tries) {
        val r = intParser(t)
        println("'$t' -> ${r.fold({ "ok $it" }, { "err ${it.message}" })}")
    }

    val safe = intParser.orDefault(-1)
    println(listOf("3", "q").map { safe(it).getOrThrow() })

    val debug = boolParser(env.getValue("DEBUG")).getOrDefault(false)
    println("debug=$debug")
    println(boolParser("maybe").isFailure)

    val chained = runCatching { "12".toInt() * 2 }
        .map { it + 1 }
        .mapCatching { if (it > 20) error("too big: $it") else it }
        .recover { -2 }
    println(chained)

    val failing = runCatching<Int> { throw IllegalStateException("boom") }
    println(failing.exceptionOrNull()?.message)
    println(failing.isSuccess)

    val aliasMap: Map<String, Int> = mapOf("a" to 1, "b" to 2)
    println(aliasMap.entries.sumOf { it.value })
    println(aliasMap.mapValues { (_, v) -> v * 10 })
    println(env.keys.sorted().joinToString(","))
    println(env.filterKeys { it.startsWith("P") })
}
