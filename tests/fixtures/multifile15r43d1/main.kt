@file:JvmMultifileClass
@file:JvmName("Util")

package p.q

fun greet(name: String): String = "hi " + name

fun maybe(name: String?): String = name ?: "none"

fun twice(n: Int): Int = n * 2

fun main() {
    println(greet("a"))
    println(maybe(null))
    println(twice(3))
}
