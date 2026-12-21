val <T : Comparable<T>> List<T>.best: T get() = this.sorted()[0]

fun <T : Comparable<T>> List<T>.best2(): T = this.sorted()[0]

fun <T : Comparable<T>> List<T>.maxOf1(): T? = this.maxOrNull()

fun <T : Comparable<T>> List<T>.max1(): T = this.max()

fun <T : Comparable<T>> T.atLeast(lo: T): T = this.coerceAtLeast(lo)

fun <T : Comparable<T>> List<T>.first1(): T = this.first()

fun useProp(xs: List<Int>): Int = xs.best

fun useFun(xs: List<Int>): Int = xs.best2()

fun useBlock(xs: List<Int>): Int {
    val y: Int = xs.best
    return y
}

fun useReturn(xs: List<Int>): Int {
    return xs.best
}

fun useOp(xs: List<Int>): Int = xs.best + 0

fun main() {
    println(useProp(listOf(3, 1, 2)))
    println(useFun(listOf(3, 1, 2)))
    println(useBlock(listOf(3, 1, 2)))
    println(useReturn(listOf(3, 1, 2)))
    println(useOp(listOf(3, 1, 2)))
    println(listOf(3, 1, 2).best)
    println(listOf("b", "a").best)
    println(listOf(3, 1, 2).best2())
    println(listOf(3, 1, 2).maxOf1())
    println(listOf(3, 1, 2).max1())
    println(3.atLeast(2))
    println(listOf(3, 1, 2).first1())
}
