fun gen(): Sequence<Int> = sequence {
    var i = 0
    while (true) {
        yield(i)
        i += 2
    }
}

fun main() {
    println(gen().take(4).toList())
}
