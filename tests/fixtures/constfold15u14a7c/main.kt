fun ch(): Char = "ab"[0]

fun eq(): Boolean = "abc".equals("abc")

fun str(): String = "abc".toString()

fun len(): Int = "x".plus("y").length

fun main() {
    println(ch())
    println(eq())
    println(str())
    println(len())
}
