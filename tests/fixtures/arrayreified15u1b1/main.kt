inline fun <reified T> mk(n: Int, x: T) = Array(n) { x }

inline fun <reified T> mk2(n: Int, x: T): Array<T> = Array(n) { x }

inline fun <reified T> nul(n: Int): Array<T?> = arrayOfNulls<T>(n)

fun main() {
    val a = mk(3, 5)
    println(a.joinToString())
    val b = mk2(2, "s")
    println(b.joinToString())
    val c = nul<String>(3)
    println(c.size)
    val d = nul<Int>(2)
    println(d.size)
}
