@file:JvmMultifileClass
@file:JvmName("Util")

package p.q

fun apply3(x: Int): Int {
    val f = { y: Int -> y + x }
    return f(3)
}

fun main() {
    println(apply3(4))
}
