fun counter(): Sequence<Int> = sequence {
    var i = 5
    while (true) {
        yield(i)
        i++
    }
}

fun main() {
    println(counter().take(4).toList())
}
