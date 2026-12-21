class TransientError(val attempt: Int) : Exception("transient failure on attempt $attempt")
class FatalError(msg: String) : Exception(msg)

class Flaky(private val failuresBeforeSuccess: Int, private val fatalOn: Int = -1) {
    var calls = 0
        private set

    fun call(): String {
        calls++
        if (calls == fatalOn) throw FatalError("fatal on call $calls")
        if (calls <= failuresBeforeSuccess) throw TransientError(calls)
        return "payload#$calls"
    }
}

inline fun <T> retry(times: Int, onRetry: (Int, Exception) -> Unit = { _, _ -> }, block: () -> T): T {
    var attempt = 0
    while (true) {
        attempt++
        try {
            return block()
        } catch (e: TransientError) {
            if (attempt >= times) throw e
            onRetry(attempt, e)
        }
    }
}

class Resource(val name: String, private val log: MutableList<String>) : AutoCloseable {
    init {
        log += "open $name"
    }

    fun use(fail: Boolean): Int {
        if (fail) throw IllegalStateException("$name broke")
        return name.length
    }

    override fun close() {
        log += "close $name"
    }
}

fun withResource(name: String, fail: Boolean, log: MutableList<String>): String {
    val r = Resource(name, log)
    return try {
        "value ${r.use(fail)}"
    } catch (e: IllegalStateException) {
        "recovered: ${e.message}"
    } finally {
        r.close()
        log += "finally $name"
    }
}

fun parseOrDefault(s: String, default: Int): Int {
    var result = default
    try {
        result = s.toInt()
    } catch (e: NumberFormatException) {
        result = -1
    } finally {
        result *= 2
    }
    return result
}

fun main() {
    val lines = mutableListOf<String>()
    val svc = Flaky(failuresBeforeSuccess = 2)
    val got = retry(times = 5, onRetry = { n, e -> lines += "retry after $n: ${e.message}" }) { svc.call() }
    println("got=$got calls=${svc.calls}")
    lines.forEach(::println)

    val stubborn = Flaky(failuresBeforeSuccess = 10)
    try {
        retry(times = 3) { stubborn.call() }
    } catch (e: TransientError) {
        println("gave up at attempt ${e.attempt}, calls=${stubborn.calls}")
    }

    val fatal = Flaky(failuresBeforeSuccess = 0, fatalOn = 1)
    val outcome = runCatching { retry(times = 2) { fatal.call() } }
    println("fatal: ${outcome.exceptionOrNull()?.message} isFailure=${outcome.isFailure}")

    val log = mutableListOf<String>()
    println(withResource("db", false, log))
    println(withResource("cache", true, log))
    println(log)

    println(parseOrDefault("21", 0))
    println(parseOrDefault("x", 7))

    var depth = 0
    fun nested(n: Int): Int {
        depth++
        try {
            if (n == 0) throw FatalError("bottom")
            return nested(n - 1) + 1
        } finally {
            depth--
        }
    }
    val caught = try {
        nested(4)
    } catch (e: FatalError) {
        -(e.message?.length ?: 0)
    }
    println("caught=$caught depth=$depth")
}
