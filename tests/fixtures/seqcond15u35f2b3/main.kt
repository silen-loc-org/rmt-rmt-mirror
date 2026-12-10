fun gen(): Sequence<Int> = sequence {
    var i = 1
    while (true) {
        if (i % 3 == 0) yield(i)
        i++
    }
}

fun main() {
    println(gen().take(5).toList())
}
