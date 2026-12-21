class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }

    fun sum(vararg xs: In): Int = xs.sumOf { it.k }
}

fun total(vararg xs: Outer<String>.In): Int = xs.sumOf { it.k }

fun main() {
    val o = Outer("x")
    println(o.sum(o.In(1), o.In(2)))
    println(total(Outer("a").In(4), Outer("b").In(5)))
}
