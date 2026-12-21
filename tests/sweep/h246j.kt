sealed class AppError(message: String, val code: Int) : Exception(message) {
    class NotFound(val key: String) : AppError("not found: $key", 404)

    class Invalid(val field: String, reason: String) : AppError("invalid $field: $reason", 400)

    open class Internal(cause: Throwable? = null) : AppError("internal", 500) {
        init {
            if (cause != null) initCause(cause)
        }
    }
}

class Timeout(val ms: Long) : RuntimeException("timeout after ${ms}ms")

class Repo(private val data: Map<String, Int>) {
    private var reads = 0

    fun get(key: String): Int {
        reads++
        if (key.isBlank()) throw AppError.Invalid("key", "blank")
        return data[key] ?: throw AppError.NotFound(key)
    }

    fun slow(ms: Long): Nothing = throw Timeout(ms)

    fun reads(): Int = reads
}

fun parseAge(s: String): Result<Int> = runCatching {
    val n = s.trim().toIntOrNull() ?: throw IllegalArgumentException("not a number: '$s'")
    require(n in 0..150) { "out of range: $n" }
    n
}

fun describe(t: Throwable): String = when (t) {
    is AppError.NotFound -> "404 ${t.key}"
    is AppError -> "app ${t.code} ${t.message}"
    is Timeout -> "timeout ${t.ms}"
    is IllegalArgumentException -> "arg ${t.message}"
    else -> "other ${t::class.simpleName}"
}

fun lookupAll(repo: Repo, keys: List<String>): Pair<List<Int>, List<String>> {
    val ok = mutableListOf<Int>()
    val errs = mutableListOf<String>()
    for (k in keys) {
        try {
            ok += repo.get(k)
        } catch (e: AppError.NotFound) {
            errs += "nf:${e.key}"
        } catch (e: AppError) {
            errs += "app:${e.code}"
        } finally {
            errs += "checked:$k"
        }
    }
    return ok to errs
}

fun risky(n: Int): Int {
    try {
        if (n < 0) throw IllegalStateException("neg")
        return n * 2
    } catch (e: IllegalStateException) {
        return -1
    } finally {
        println("finally for $n")
    }
}

fun main() {
    val repo = Repo(mapOf("a" to 1, "b" to 2))
    println(lookupAll(repo, listOf("a", "zz", " ", "b")))
    println("reads=${repo.reads()}")

    listOf("42", " 7 ", "x1", "200").forEach { s ->
        val r = parseAge(s)
        val why = r.exceptionOrNull()?.let { describe(it) } ?: "-"
        println("$s -> ${r.getOrElse { -1 }} ok=${r.isSuccess} $why")
    }
    println(parseAge("30").getOrNull())
    println(parseAge("-1").exceptionOrNull()?.message)
    println(parseAge("5").map { it * 10 }.getOrDefault(0))
    println(parseAge("q").fold(onSuccess = { "yes $it" }, onFailure = { "no ${it.javaClass.simpleName}" }))

    val results = listOf(
        runCatching { repo.get("a") },
        runCatching { repo.get("") },
        runCatching { repo.slow(250) },
        runCatching { repo.get("nope") },
    )
    results.forEach { r ->
        println(r.fold({ "value $it" }, { describe(it) }))
    }

    val wrapped = AppError.Internal(IllegalStateException("disk"))
    println(wrapped.message)
    println(wrapped.cause?.message)
    println(wrapped.code)
    println(describe(wrapped))
    println(describe(Timeout(5)))
    println(describe(NoSuchElementException("x")))

    println(risky(4))
    println(risky(-4))

    try {
        repo.slow(9)
    } catch (t: Timeout) {
        println("caught ${t.ms}")
    }

    val chained = runCatching { parseAge("abc").getOrThrow() }.recover { 99 }
    println(chained.getOrNull())
    val nested = runCatching {
        runCatching { throw AppError.NotFound("deep") }.getOrThrow()
    }
    println(nested.exceptionOrNull() is AppError.NotFound)
    println((nested.exceptionOrNull() as? AppError)?.code)
}
