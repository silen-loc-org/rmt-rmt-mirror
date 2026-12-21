sealed class Either<out L, out R> {
    data class Left<out L>(val value: L) : Either<L, Nothing>()
    data class Right<out R>(val value: R) : Either<Nothing, R>()

    inline fun <T> fold(onLeft: (L) -> T, onRight: (R) -> T): T = when (this) {
        is Left -> onLeft(value)
        is Right -> onRight(value)
    }

    inline fun <R2> map(f: (R) -> R2): Either<L, R2> = when (this) {
        is Left -> this
        is Right -> Right(f(value))
    }

    inline fun <R2> flatMap(f: (R) -> Either<@UnsafeVariance L, R2>): Either<L, R2> = when (this) {
        is Left -> this
        is Right -> f(value)
    }

    fun getOrElse(default: @UnsafeVariance R): R = when (this) {
        is Left -> default
        is Right -> value
    }
}

typealias Result2<T> = Either<String, T>

fun parseInt(s: String): Result2<Int> =
    s.trim().toIntOrNull()?.let { Either.Right(it) } ?: Either.Left("not a number: '$s'")

fun positive(n: Int): Result2<Int> =
    if (n > 0) Either.Right(n) else Either.Left("not positive: $n")

fun half(n: Int): Result2<Int> =
    if (n % 2 == 0) Either.Right(n / 2) else Either.Left("odd: $n")

fun pipeline(input: String): Result2<Int> =
    parseInt(input).flatMap { positive(it) }.flatMap { half(it) }.map { it * 10 }

fun <T> List<Either<String, T>>.partitionEither(): Pair<List<String>, List<T>> {
    val lefts = mutableListOf<String>()
    val rights = mutableListOf<T>()
    for (e in this) {
        e.fold({ lefts += it }, { rights += it })
    }
    return lefts to rights
}

inline fun <T, E> runCatching2(block: () -> T, onError: (Throwable) -> E): Either<E, T> =
    try {
        Either.Right(block())
    } catch (t: Throwable) {
        Either.Left(onError(t))
    }

fun main() {
    val inputs = listOf("8", " 12 ", "7", "abc", "-4", "0", "100")
    val results = inputs.map { pipeline(it) }
    for ((input, r) in inputs.zip(results)) {
        val text = r.fold({ "error: $it" }, { "ok: $it" })
        println("[$input] $text")
    }
    val (errors, values) = results.partitionEither()
    println("errors=${errors.size} values=$values")
    println(errors.first())

    val chained: Either<String, String> = parseInt("9").map { "n=$it" }
    println(chained)
    println(chained.getOrElse("fallback"))
    println(parseInt("x").getOrElse(-1))
    println(half(5) is Either.Left)

    val safe = runCatching2({ 10 / (inputs.size - 7) }, { "div: ${it.message}" })
    println(safe.fold({ it }, { "value $it" }))
    val safe2 = runCatching2({ "abc".substring(1) }, { "oops" })
    println(safe2.fold({ it }, { it.uppercase() }))

    val nums: List<Either<String, Int>> = listOf(Either.Right(1), Either.Left("e1"), Either.Right(3))
    val total = nums.sumOf { it.getOrElse(0) }
    println("total=$total")
    println(nums.map { it.map { x -> x * x } }.filterIsInstance<Either.Right<Int>>().map { it.value })
}
