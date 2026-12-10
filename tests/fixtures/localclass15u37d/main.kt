fun countDown(from: Int): Int {
    class Tick(val n: Int) {
        fun next(): Tick = Tick(n - 1)
    }
    return Tick(from).next().n
}

fun main() {
    println(countDown(4))
}
