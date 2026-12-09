object Counter {
    var n = 1
        get() = field * 3

    fun show() = n + 1
}

fun main() {
    println(Counter.show())
    println(Counter.n)
}
