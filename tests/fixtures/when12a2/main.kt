fun pick(n: Int): Int {
    val x = when (n) {
        1 -> 5
        2 -> 7
        else -> 6
    }
    return x + 1
}

fun words(n: Int) {
    println(when (n) {
        1 -> "a"
        else -> "b"
    })
}

fun counted(n: Int) {
    var i = 0
    while (i < n) {
        when (i) {
            0 -> println("zero")
            1 -> println("one")
            2 -> {
                println("two")
                println("again")
            }
        }
        i = i + 1
    }
}

fun main() {
    println(pick(2))
    words(1)
    counted(3)
}
