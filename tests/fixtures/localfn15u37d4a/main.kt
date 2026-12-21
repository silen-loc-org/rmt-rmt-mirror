fun main() {
    class Tick(val n: Int)
    fun show(t: Tick): Int = t.n + 1
    println(show(Tick(5)))
}
