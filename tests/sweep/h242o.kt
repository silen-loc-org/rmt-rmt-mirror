import java.io.BufferedReader
import java.io.StringReader

class Config @JvmOverloads constructor(
    val name: String,
    val retries: Int = 3,
    val verbose: Boolean = false
) {
    override fun toString(): String = "Config(name=$name, retries=$retries, verbose=$verbose)"

    companion object {
        @JvmStatic
        fun defaults(): Config = Config("default")

        @JvmStatic
        @JvmOverloads
        fun named(prefix: String, suffix: String = "x"): Config = Config(prefix + suffix)
    }
}

data class Money(val cents: Long) {
    override fun toString(): String = "$" + cents / 100 + "." + (cents % 100).toString().padStart(2, '0')
}

fun parseNumber(s: String): Result<Int> = runCatching { s.trim().toInt() }

fun sumLines(text: String): Pair<Int, Int> {
    var good = 0
    var bad = 0
    StringReader(text).use { reader ->
        BufferedReader(reader).useLines { lines ->
            lines.forEach { line ->
                parseNumber(line).onSuccess { good += it }.onFailure { bad++ }
            }
        }
    }
    return good to bad
}

fun safeDivide(a: Int, b: Int): Result<Int> = runCatching {
    require(b != 0) { "cannot divide $a by zero" }
    a / b
}

fun main() {
    println(parseNumber("42"))
    println(parseNumber(" x ").isFailure)
    println(parseNumber("nope").getOrElse { -1 })
    println(parseNumber("7").getOrNull())
    println(parseNumber("8").map { it * 2 }.getOrThrow())

    println(sumLines("10\n20\nabc\n  5 \n\n"))

    println(safeDivide(9, 3))
    println(safeDivide(1, 0).exceptionOrNull()?.message)
    val chained = safeDivide(20, 4).mapCatching { safeDivide(100, it).getOrThrow() }
    println(chained)

    println(runCatching { error("boom") }.exceptionOrNull()?.message)

    println(Config("svc"))
    println(Config("svc", 5))
    println(Config("svc", verbose = true))
    println(Config.defaults())
    println(Config.named("api"))
    println(Config.named("api", "-v2"))

    println(Money(12345))
    println(Money(7))
    println(listOf(Money(100), Money(250)).joinToString(" + "))

    val lines = StringReader("alpha\nbeta").use { it.readText().lines().size }
    println("lines=$lines")
}
