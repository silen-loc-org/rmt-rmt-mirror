fun check(n: Int, line: String): Int {
    if (n != 2) throw RuntimeException("malformed [$line]")
    return n
}

fun main() {
    println(check(2, "x"))
}
