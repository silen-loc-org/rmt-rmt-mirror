// `compareTo` and `<`/`>` on a value of the second bound of `T : Number, T : Comparable<T>` (kotlinc casts the
// receiver to `Comparable` before the call).
class Bounded<T>(val value: T) where T : Number, T : Comparable<T> {
    fun doubled(): Double = value.toDouble() * 2

    fun isAbove(other: Bounded<T>): Boolean = value.compareTo(other.value) > 0

    fun cmp(x: T): Int = value.compareTo(x)

    fun above(other: Bounded<T>): Boolean = value > other.value

    fun below(x: T): Boolean = value < x

    fun eq(x: T): Boolean = value.compareTo(x) == 0
}

fun main() {
    val a = Bounded(3)
    val b = Bounded(2)
    println(a.isAbove(b))
    println(a.cmp(5))
    println(a.doubled())
    println(a.above(b))
    println(a.below(7))
    println(a.eq(3))
}
