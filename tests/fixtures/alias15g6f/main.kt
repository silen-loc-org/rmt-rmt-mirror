@Deprecated("old", ReplaceWith("New"))
typealias Old = String

typealias Plain = Int

fun main() {
    val s: Old = "x"
    val n: Plain = 2
    println(s)
    println(n)
}
