// Exceptions: a custom hierarchy, try/catch/finally with values, use {} on AutoCloseable.
open class AppException(message: String, val code: Int) : Exception(message)
class NotFound(what: String) : AppException("not found: $what", 404)
class Invalid(val field: String) : AppException("invalid $field", 422)

class Resource(private val id: String) : AutoCloseable {
    init {
        println("open $id")
    }
    fun read(): String = if (id.startsWith("bad")) throw Invalid(id) else "data-$id"
    override fun close() {
        println("close $id")
    }
}

fun find(key: String): Int = when (key) {
    "one" -> 1
    "two" -> 2
    else -> throw NotFound(key)
}

fun parseAll(items: List<String>): List<Int> {
    val out = mutableListOf<Int>()
    for (s in items) {
        try {
            out += s.toInt()
        } catch (e: NumberFormatException) {
            out += -1
            continue
        } finally {
            out += 0
        }
    }
    return out
}

fun compute(x: Int): String {
    return try {
        if (x < 0) throw IllegalStateException("negative")
        "ok ${100 / x}"
    } catch (e: ArithmeticException) {
        "div: ${e.message}"
    } finally {
        println("finally for $x")
    }
}

fun main() {
    for (k in listOf("one", "three")) {
        try {
            println("found ${find(k)}")
        } catch (e: AppException) {
            println("${e::class.simpleName} ${e.code} ${e.message}")
        }
    }
    println(parseAll(listOf("4", "x", "9")))
    println(compute(5))
    println(compute(0))
    println(compute(-1).length)
    for (id in listOf("good", "bad1")) {
        try {
            Resource(id).use { r -> println(r.read()) }
        } catch (e: Invalid) {
            println("invalid field=${e.field} code=${e.code}")
        }
    }
    val r = runCatching { find("two") * 10 }.getOrElse { -1 }
    println(r)
    println(runCatching { find("zzz") }.exceptionOrNull()?.message)
}
