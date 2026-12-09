@file:JvmMultifileClass
@file:JvmName("Util")

package p.q

private fun pad(s: String, n: Int = 2): String = s + n

fun show(): String = pad("x")

fun main() {
    println(show())
}
