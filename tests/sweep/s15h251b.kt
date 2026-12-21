val lefts = mutableListOf<String>()
val rights = mutableListOf<String>()

inline fun <T> pick(c: Boolean, a: () -> T, b: () -> T): T = when (c) {
    true -> a()
    false -> b()
}

sealed class Either<out L, out R> {
    data class Left<out L>(val value: L) : Either<L, Nothing>()
    data class Right<out R>(val value: R) : Either<Nothing, R>()

    inline fun <T> fold(onLeft: (L) -> T, onRight: (R) -> T): T = when (this) {
        is Left -> onLeft(value)
        is Right -> onRight(value)
    }
}

fun partition(items: List<Either<String, Int>>): Pair<List<String>, List<Int>> {
    val errors = mutableListOf<String>()
    val values = mutableListOf<Int>()
    for (e in items) {
        e.fold({ errors += it }, { values += it })
    }
    return errors to values
}

fun main() {
    pick(true, { lefts.clear() }, { rights.clear() })
    pick(false, { lefts.add("a") }, { rights.add("b") })
    println("$lefts $rights")
    val u = pick(false, { lefts.clear() }, { rights.clear() })
    println(u)
    val n = pick(true, { 1 }, { 2 })
    println(n)
    val (errors, values) = partition(listOf(Either.Left("x"), Either.Right(3), Either.Left("y")))
    println("errors=$errors values=$values")
}
