class Box<T : CharSequence>(val value: T)

fun <T : Comparable<T>> pick(a: T, b: T): T = if (a > b) a else b

fun main() {
    println(Box("x").value)
    println(pick(1, 2))
}
