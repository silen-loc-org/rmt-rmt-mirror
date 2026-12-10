// Row 15u39j: an extension on a supertype of a generic subclass, with the subclass built by a qualified nested name.
sealed class Outcome<out T>

data class Good<T>(val value: T) : Outcome<T>()

fun <T, R> Outcome<T>.map(f: (T) -> R): Outcome<R> = when (this) {
    is Good -> Good(f(value))
}

fun <T> Outcome<T>.size(): Int = when (this) {
    is Good -> 1
}

class Outer {
    class Box<U>(val value: U)

    class Pair2<A, B>(val first: A, val second: B)
}

fun main() {
    println(Good(listOf(1, 2)).map { it.size })
    println(Good("abc").map { it.length }.size())
    val box = Outer.Box(listOf(3))
    println(box.value.size)
    val pair = Outer.Pair2<String, Int>("k", 5)
    println(pair.first + pair.second)
}
