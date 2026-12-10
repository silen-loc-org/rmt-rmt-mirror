// A generic Either type with map, flatMap, fold, and a validation pipeline; errors flow through a chain.
sealed class Either<L, R> {
    class Left<L, R>(val error: L) : Either<L, R>()

    class Right<L, R>(val value: R) : Either<L, R>()

    fun <T> map(f: (R) -> T): Either<L, T> = when (this) {
        is Left -> Left(error)
        is Right -> Right(f(value))
    }

    fun <T> flatMap(f: (R) -> Either<L, T>): Either<L, T> = when (this) {
        is Left -> Left(error)
        is Right -> f(value)
    }

    fun <T> fold(onLeft: (L) -> T, onRight: (R) -> T): T = when (this) {
        is Left -> onLeft(error)
        is Right -> onRight(value)
    }

    override fun toString(): String = fold({ "Left($it)" }, { "Right($it)" })
}

fun parseInt(s: String): Either<String, Int> {
    val n = s.toIntOrNull()
    return if (n != null) Either.Right<String, Int>(n) else Either.Left<String, Int>("not a number: $s")
}

fun checkPositive(n: Int): Either<String, Int> =
    if (n > 0) Either.Right<String, Int>(n) else Either.Left<String, Int>("not positive: $n")

fun halve(n: Int): Either<String, Int> =
    if (n % 2 == 0) Either.Right<String, Int>(n / 2) else Either.Left<String, Int>("odd: $n")

fun pipeline(s: String): Either<String, Int> =
    parseInt(s).flatMap { checkPositive(it) }.flatMap { halve(it) }.map { it * 10 }

fun main() {
    for (s in listOf("8", "7", "-4", "abc", "0")) {
        val r = pipeline(s)
        println("$s -> $r")
    }
    val total = listOf("2", "4", "6").map { pipeline(it) }.fold(0) { acc, e ->
        acc + e.fold({ 0 }, { it })
    }
    println(total)
    val msg = pipeline("9").fold({ "failed: $it" }, { "ok: $it" })
    println(msg)
    println(pipeline("16").map { it + 1 }.fold({ -1 }, { it }))
}
