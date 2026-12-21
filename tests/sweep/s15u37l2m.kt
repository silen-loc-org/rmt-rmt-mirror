class Holder {
    val <T : Comparable<T>> List<T>.best: T get() = this.sorted()[0]
    fun use(xs: List<Int>): Int = xs.best
    fun useBlock(xs: List<Int>): Int {
        val y: Int = xs.best
        return y
    }
    fun useOp(xs: List<Int>): Int = xs.best + 10
}

val <T : Comparable<T>> List<T>.top: T get() = this.sorted()[0]

fun <T : Comparable<T>> List<T>.best2(): T = this.sorted()[0]

fun useTop(xs: List<Int>): Int = xs.top

fun useReturn(xs: List<Int>): Int {
    return xs.top * 2
}

fun main() {
    val h = Holder()
    println(h.use(listOf(3, 1, 2)))
    println(h.useBlock(listOf(7, 5)))
    println(h.useOp(listOf(4, 9)))
    println(with(h) { listOf(4, 2).best })
    println(with(h) { listOf("z", "y").best })
    println(useTop(listOf(8, 6)))
    println(useReturn(listOf(8, 6)))
    println(listOf(3, 1, 2).top)
    println(listOf(3, 1, 2).best2())
}
