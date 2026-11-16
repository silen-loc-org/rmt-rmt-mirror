data class P(val a: Int, val b: String)

fun f(): String {
    val (x, y) = P(1, "a")
    return "$x $y"
}

fun e(p: P): Int {
    var (x, _) = p
    x = x + 1
    return x
}

fun main() {
    println(f())
    println(e(P(1, "a")))
}
