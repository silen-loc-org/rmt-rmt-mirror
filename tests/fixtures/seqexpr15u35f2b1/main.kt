fun gen(): Sequence<Int> = sequence {
    var i = 1
    while (true) {
        yield(i * 2)
        i++
    }
}

fun main() {
    println(gen().take(4).toList())
}
