fun total(a: Int, b: Int): Int {
    fun twice(x: Int): Int = x * 2
    return twice(a) + twice(b)
}

fun label(n: String): Int {
    fun String.doubled(): Int = length * 2
    return n.doubled()
}

fun main() {
    println(total(1, 2))
    println(label("xy"))
}
