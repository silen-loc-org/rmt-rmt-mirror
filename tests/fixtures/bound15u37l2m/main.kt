class Holder {
    val <T : Comparable<T>> List<T>.best: T get() = this.sorted()[0]
    fun use(xs: List<Int>): Int = xs.best
}

fun main() {
    val h = Holder()
    println(h.use(listOf(3, 1, 2)))
    println(with(h) { listOf(4, 2).best })
}
