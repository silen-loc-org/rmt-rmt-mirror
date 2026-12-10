// Exceptions: a custom hierarchy, finally ordering, runCatching chains, and rethrow with context.
open class AppError(message: String, val code: Int) : RuntimeException(message)

class ParseError(msg: String) : AppError("parse: $msg", 2)

class LimitError(val limit: Int) : AppError("limit $limit exceeded", 3)

val journal = mutableListOf<String>()

fun parseCount(text: String): Int {
    try {
        val n = text.trim().toIntOrNull() ?: throw ParseError("'$text'")
        if (n > 50) throw LimitError(50)
        journal.add("ok $n")
        return n
    } catch (e: ParseError) {
        journal.add("parse-failed")
        return -1
    } finally {
        journal.add("done $text")
    }
}

fun process(items: List<String>): Int {
    var total = 0
    for (item in items) {
        try {
            total += parseCount(item)
        } catch (e: AppError) {
            journal.add("app ${e.code}: ${e.message}")
            if (e.code == 3) throw IllegalStateException("aborted at '$item'", e)
        }
    }
    return total
}

fun safeDivide(a: Int, b: Int): Result<Int> = runCatching { a / b }

fun describe(r: Result<Int>): String =
    r.map { "value $it" }.getOrElse { "error ${it::class.simpleName}" }

fun main() {
    println(parseCount("12"))
    println(parseCount("x"))
    println(journal.takeLast(4))

    journal.clear()
    println(process(listOf("1", "2", "zz", "3")))
    println(journal)

    journal.clear()
    try {
        process(listOf("4", "99", "5"))
    } catch (e: IllegalStateException) {
        println("caught: ${e.message} cause=${e.cause?.message}")
    }
    println(journal.size)

    println(describe(safeDivide(10, 3)))
    println(describe(safeDivide(1, 0)))
    val chained = safeDivide(20, 4).map { it * 2 }.recover { 0 }
    println(chained.getOrNull())

    val nested = runCatching {
        try {
            error("inner")
        } finally {
            journal.add("cleanup")
        }
    }
    println(nested.exceptionOrNull()?.message)
    println(journal.last())

    val code = try {
        throw LimitError(7)
    } catch (e: AppError) {
        e.code * 10
    }
    println(code)
    println(runCatching { parseCount("77") }.isFailure)
    println(ParseError("q").message)
}
