inline fun <reified T> nest(n: Int, x: T): Array<Array<T>> = Array(n) { arrayOf(x) }

inline fun <reified T> mk2(n: Int, x: T): Array<T> = Array(n) { x }

fun main() {
    val a = nest<String>(2, "a")
    println(a.size)
    println(a.contentDeepToString())
    println(nest<Long>(2, 3L).size)
    println(nest<Int>(3, 7)[1].size)
    val b = mk2(2, "s")
    println(b.size)
    println(mk2(3, 1).joinToString())
}
