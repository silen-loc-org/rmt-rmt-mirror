fun digits(text: String): Int = Integer.parseInt(text) * 2

fun main() {
    println(digits("21"))
    println(Math.min(-3, 2))
    println(Integer.signum(-5))
    val big = Math.max(10, digits("1"))
    println(big)
    println(Integer.parseInt("7", 10))
}
