fun doubled(): Sequence<Int> = sequence {
    var i = 1
    while (true) {
        yield(i * 2)
        i++
    }
}

fun stepped(): Sequence<Int> = sequence {
    var i = -7
    while (true) {
        yield(i * -3)
        i += 3
    }
}

fun main() {
    println(doubled().take(4).toList())
    println(stepped().take(4).toList())
}
