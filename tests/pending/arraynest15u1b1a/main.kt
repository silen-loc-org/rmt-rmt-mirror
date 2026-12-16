inline fun <reified T> nest(n: Int, x: T): Array<Array<T>> = Array(n) { arrayOf(x) }

fun main() {
    val a = nest<String>(2, "a")
    println(a.size)
    println(a.contentDeepToString())
    val b = nest<Int>(1, 7)
    println(b.contentDeepToString())
    println(nest<Long>(2, 3L).size)
}
