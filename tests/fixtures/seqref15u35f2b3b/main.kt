fun gen(): Sequence<Int> = sequence {
    var n = 2
    while (true) {
        if (run { n % 2 == 0 }) yield(n)
        n++
    }
}

fun main() {
    println(gen().take(4).toList())
}
