// Sweep of row 15u20j1f: a `vararg` parameter of an inner class of a generic class's type: a member `vararg` of
// `Outer<U>.In` elements, a top-level `vararg` of `Outer<String>.In`, a generic `vararg` of `Outer<T>.In`, and a spread.
class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }

    fun sum(vararg xs: In): Int = xs.sumOf { it.k }
}

fun total(vararg xs: Outer<String>.In): Int = xs.sumOf { it.k }

fun <T> count(vararg xs: Outer<T>.In): Int = xs.size

fun main() {
    val o = Outer("x")
    println(o.sum(o.In(1), o.In(2)))
    println(o.sum())
    println(total(Outer("a").In(4), Outer("b").In(5)))
    val parts = arrayOf(Outer("c").In(6), Outer("d").In(7))
    println(total(*parts))
    println(count(Outer(1).In(1), Outer(2).In(2), Outer(3).In(3)))
}
