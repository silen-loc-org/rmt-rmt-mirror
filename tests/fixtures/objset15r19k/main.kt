object Counter {
    var n = 0
        set(v) {
            field = v + 1
        }

    fun bump() {
        n = 3
    }
}

fun main() {
    Counter.bump()
    println(Counter.n)
    Counter.n = 7
    println(Counter.n)
}
