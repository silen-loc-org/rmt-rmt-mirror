inline fun <reified T> tag(): Int = 1

inline fun <reified T> label(): String = "x"

fun <T> keep(x: T): T = x

fun <T : Comparable<T>> bound(x: T): Int = 1

fun <T> pair(x: T): Int = 2

fun main() {
    println("a")
}
