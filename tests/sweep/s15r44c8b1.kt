class Counter {
    companion object {
        var n = 5
        fun bump() {
            run { n = 3 }
        }
    }
}

fun main() {
    Counter.bump()
    println(Counter.n)
}
