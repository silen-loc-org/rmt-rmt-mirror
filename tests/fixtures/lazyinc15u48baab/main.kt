class Fib {
    companion object {
        private var instances = 0
        private val shared: Fib by lazy { Fib().also { instances++ } }

        fun shared(): Fib = shared

        fun instanceCount(): Int = instances + 1
    }
}

fun main() {
    println(Fib.shared() != null)
    println(Fib.instanceCount())
}
