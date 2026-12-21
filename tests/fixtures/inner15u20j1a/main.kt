class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }

    fun take(x: In): Int = x.k + x.get()

    fun both(a: In, b: Int): Int = a.k * b
}

fun use(x: Outer<String>.In): Int = x.get() * 10

fun main() {
    val o = Outer("x")
    println(o.take(o.In(4)))
    println(o.both(o.In(2), 5))
    println(use(o.In(6)))
}
