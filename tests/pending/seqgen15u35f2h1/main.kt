fun gen(): Sequence<Int> = sequence {
    var a = 0
    var b = 1
    while (a < 10) {
        if (a % 2 == 0) yield(a)
        val t = a + b
        a = b
        b = t
    }
}

fun main() {
    println(gen().toList())
}
