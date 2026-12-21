class ParseError(msg: String) : Exception(msg)

fun parseAge(s: String): Result<Int> = runCatching {
    val n = s.trim().toIntOrNull() ?: throw ParseError("not a number: '$s'")
    require(n in 0..150) { "out of range: $n" }
    n
}

fun Result<Int>.describe(): String = fold(
    onSuccess = { "ok:$it" },
    onFailure = { "err:${it.message}" },
)

fun sumValid(inputs: List<String>): Pair<Int, Int> {
    var total = 0
    var bad = 0
    for (s in inputs) {
        val v = try {
            s.toInt()
        } catch (e: NumberFormatException) {
            bad++
            continue
        } finally {
            total += 0
        }
        if (v < 0) break
        total += v
    }
    return total to bad
}

fun classify(xs: IntArray): List<String> {
    val out = mutableListOf<String>()
    var i = 0
    while (true) {
        if (i >= xs.size) break
        val label = try {
            if (xs[i] == 0) throw IllegalStateException("zero at $i")
            100 / xs[i]
        } catch (e: IllegalStateException) {
            i++
            out += "skip(${e.message})"
            continue
        } catch (e: ArithmeticException) {
            "arith"
        }
        out += label.toString()
        i++
    }
    return out
}

fun firstGood(lines: List<String>): Int? {
    var found: Int? = null
    for (line in lines) {
        found = try {
            line.toInt().takeIf { it > 10 } ?: throw ParseError("small $line")
        } catch (e: ParseError) {
            if (line.startsWith("!")) break
            continue
        }
        if (found != null) break
    }
    return found
}

fun chain(s: String): String {
    val r = parseAge(s)
        .map { it * 2 }
        .mapCatching { if (it > 200) error("too big: $it") else it }
        .recover { -1 }
    return r.getOrThrow().toString()
}

fun main() {
    val inputs = listOf("42", " 7 ", "abc", "200", "-5", "151")
    for (s in inputs) println("'$s' -> ${parseAge(s).describe()}")

    val good = parseAge("30").getOrDefault(0)
    val bad = parseAge("x").getOrElse { -99 }
    println("good=$good bad=$bad")
    println(parseAge("12").map { it + 1 }.isSuccess)
    println(parseAge("zz").isFailure)
    println(parseAge("55").exceptionOrNull())
    println(parseAge("400").exceptionOrNull()?.message)

    println(sumValid(listOf("1", "x", "2", "3", "-1", "100")))
    println(sumValid(listOf("5", "6", "y")))
    println(classify(intArrayOf(4, 0, 5, 0, 20, 3)))
    println(firstGood(listOf("3", "x", "12", "40")))
    println(firstGood(listOf("9", "!", "50")))
    println(firstGood(listOf("1", "2")))

    println(listOf("10", "100", "300", "q").map { chain(it) })

    val results = inputs.map { runCatching { it.trim().toInt() * 3 } }
    val oks = results.mapNotNull { it.getOrNull() }
    val fails = results.count { it.isFailure }
    println("oks=$oks fails=$fails")

    var attempts = 0
    val value = run {
        var out: Result<String>? = null
        while (attempts < 5 && out?.isSuccess != true) {
            attempts++
            out = runCatching { if (attempts < 3) throw IllegalStateException("try $attempts") else "done@$attempts" }
        }
        out?.getOrNull() ?: "gave up"
    }
    println("$value after $attempts")
}
