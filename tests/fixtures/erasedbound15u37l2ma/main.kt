class Holder {
    val <T : Comparable<T>> List<T>.best: T get() = this.sorted()[0]
    fun f(xs: List<Int>): Int = if (xs.best > 1) xs.best else 0
    fun g(xs: List<Int>, k: Int): Int = when (k) {
        1 -> xs.best
        else -> 0
    }
}

class B<T : Comparable<T>>(val v: T)

fun h(b: B<Int>): Int = if (b.v > 1) b.v else 0

fun main() {
    val hd = Holder()
    println(hd.f(listOf(3, 1, 2)))
    println(hd.f(listOf(0, 1, 2)))
    println(hd.g(listOf(3, 1, 2), 1))
    println(hd.g(listOf(3, 1, 2), 2))
    println(h(B(5)))
    println(h(B(0)))
}
