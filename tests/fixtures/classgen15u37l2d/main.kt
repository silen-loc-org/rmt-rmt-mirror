// A generic member extension property of a generic class: its own type parameter is numbered after the class's
// two, and its getter's type uses the class's parameter (`Pair<X, T>`).
class Holder<X, Y : Any>(val seed: X) {
    val <T> List<T>.m: T get() = this[0]
    val <T> List<T>.pick: Pair<X, T> get() = Pair(seed, this[0])
    fun first(xs: List<String>): String = xs.m
    fun both(xs: List<String>): Pair<X, String> = xs.pick
}

fun main() {
    val h = Holder<Int, String>(1)
    println(h.first(listOf("a")))
    println(h.both(listOf("a", "b")))
    println(with(h) { listOf(5, 6).m })
}
